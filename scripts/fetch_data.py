#!/usr/bin/env python3

from __future__ import annotations

import html
import hashlib
import json
import re
import subprocess
import sys
import time
import urllib.error
import urllib.parse
import urllib.request
import xml.etree.ElementTree as ET
from typing import Any
from dataclasses import dataclass
from datetime import date, datetime, timedelta, timezone
from pathlib import Path


USER_AGENT = "amsdash/0.2 (+https://local.mac)"
NEWS_FEED = "https://feeds.bbci.co.uk/news/rss.xml"
BUSINESS_FEED = "https://feeds.bbci.co.uk/news/business/rss.xml"
SPACE_NEWS_API = "https://api.spaceflightnewsapi.net/v4/articles/?limit=6"
FOOTBALL_WEB_PAGES = "https://www.footballwebpages.co.uk"
JOLPICA_BASE = "https://api.jolpi.ca/ergast/f1"
ONS_INFLATION_BASE = "https://www.ons.gov.uk/economy/inflationandpriceindices/bulletins/consumerpriceinflation/{slug}"
ISA_EASY_RESULTS = "https://www.money.co.uk/savings-accounts/instant-access-cash-isas/results"
ISA_FIXED_RESULTS = "https://www.money.co.uk/savings-accounts/fixed-rate-cash-isas/results"
MORTGAGE_ROUNDUP_URL = "https://moneyfactscompare.co.uk/news/mortgages/best-uk-residential-mortgage-rates-this-week/"
TODAY = date.today()
FOOTBALL_LEAGUES = [
    ("premier-league", "Premier League"),
    ("championship", "Championship"),
    ("league-one", "League One"),
    ("league-two", "League Two"),
    ("scottish-premiership", "Scottish Premiership"),
]
MARKET_RANGES = ["1D", "1W", "1M", "3M", "6M", "1Y", "5Y"]
HELPER_CACHE_DIR = Path("/tmp/amsdash-cache")
JOLPICA_CACHE_TTL_SECONDS = 300


def fetch_text(url: str) -> str:
    request = urllib.request.Request(
        url,
        headers={
            "User-Agent": USER_AGENT,
            "Cache-Control": "no-cache",
            "Pragma": "no-cache",
        },
    )
    last_error: Exception | None = None
    for _ in range(2):
        try:
            with urllib.request.urlopen(request, timeout=15) as response:
                return response.read().decode("utf-8", errors="replace")
        except Exception as error:
            last_error = error

    try:
        output = subprocess.run(
            ["curl", "-LsfS", "--retry", "2", "--retry-delay", "1", "--retry-all-errors", url],
            check=True,
            capture_output=True,
            text=True,
        )
        return output.stdout
    except subprocess.CalledProcessError as error:
        if last_error is not None:
            raise urllib.error.URLError(
                f"{last_error} (curl fallback also failed: {error.returncode})"
            ) from error
        raise


def fetch_json(url: str) -> Any:
    last_error: Exception | None = None
    for attempt in range(3):
        try:
            payload = fetch_text(url)
            text = payload.strip()
            if not text:
                raise ValueError(f"empty response from {url}")
            if text.startswith("<"):
                preview = safe(text[:120]) or "HTML document"
                raise ValueError(f"non-JSON response from {url}: {preview}")
            return json.loads(text)
        except (json.JSONDecodeError, ValueError) as error:
            last_error = error
            if attempt == 2:
                break
    raise ValueError(f"could not decode JSON from {url}: {last_error}")


def cache_file_path(namespace: str, key: str) -> Path:
    digest = hashlib.sha256(key.encode("utf-8")).hexdigest()
    return HELPER_CACHE_DIR / namespace / f"{digest}.json"


def read_cached_json(path: Path, max_age_seconds: int) -> dict | None:
    try:
        payload = json.loads(path.read_text(encoding="utf-8"))
        fetched_at = float(payload.get("fetched_at") or 0)
        data = payload.get("data")
        if not isinstance(data, dict):
            return None
        if time.time() - fetched_at > max_age_seconds:
            return None
        return data
    except Exception:
        return None


def read_stale_cached_json(path: Path) -> dict | None:
    try:
        payload = json.loads(path.read_text(encoding="utf-8"))
        data = payload.get("data")
        return data if isinstance(data, dict) else None
    except Exception:
        return None


def write_cached_json(path: Path, data: dict) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(
        json.dumps({"fetched_at": time.time(), "data": data}),
        encoding="utf-8",
    )


def fetch_json_cached(url: str, namespace: str, ttl_seconds: int) -> dict:
    cache_path = cache_file_path(namespace, url)
    cached = read_cached_json(cache_path, ttl_seconds)
    if cached is not None:
        return cached

    try:
        data = fetch_json(url)
        write_cached_json(cache_path, data)
        return data
    except Exception:
        stale = read_stale_cached_json(cache_path)
        if stale is not None:
            return stale
        raise


def safe(value: object) -> str:
    text = str(value if value is not None else "")
    text = text.replace("|", "/").replace("\n", " ").replace("\r", " ")
    return " ".join(text.split())


def strip_tags(value: str) -> str:
    text = re.sub(r"<[^>]+>", " ", value, flags=re.S)
    return safe(html.unescape(text))


def slugify_label(value: str) -> str:
    return value.replace("-", " ").title()


def parse_meta(html_text: str, name: str) -> str:
    patterns = [
        rf'<meta[^>]+property="{re.escape(name)}"[^>]+content="([^"]+)"',
        rf'<meta[^>]+name="{re.escape(name)}"[^>]+content="([^"]+)"',
    ]
    for pattern in patterns:
        match = re.search(pattern, html_text, flags=re.I)
        if match:
            return safe(html.unescape(match.group(1)))
    return ""


def parse_ld_json(html_text: str) -> dict:
    for script in re.findall(
        r'<script type="application/ld\+json">(.*?)</script>', html_text, flags=re.S | re.I
    ):
        try:
            data = json.loads(script)
        except json.JSONDecodeError:
            continue
        if isinstance(data, dict) and data.get("@type") in {"ReportageNewsArticle", "NewsArticle"}:
            return data
    return {}


def fallback_series(symbol: str) -> list[float]:
    seed = 4 if symbol.startswith("M") else 7
    return [float(abs(((index * seed) % 9) - 4) + 1) for index in range(24)]


def market_config(range_code: str) -> tuple[str, str, str]:
    configs = {
        "1D": ("1d", "5m", "Today"),
        "1W": ("5d", "30m", "Last Week"),
        "1M": ("1mo", "1d", "Last Month"),
        "3M": ("3mo", "1d", "Last 3 Months"),
        "6M": ("6mo", "1d", "Last 6 Months"),
        "1Y": ("1y", "1wk", "Last 12 Months"),
        "5Y": ("5y", "1mo", "Last 5 Years"),
    }
    return configs.get(range_code, configs["1W"])


def fetch_stocks(
    range_code: str,
) -> list[tuple[str, str, float, float, str, str, str, float, float, list[float]]]:
    stocks = [
        ("META", "META", "Meta Platforms"),
        ("VWRP.L", "VWRP", "Vanguard FTSE All-World"),
        ("0P00013P6I.L", "HSBC FTSE ALL WORLD", "Index C Accumulation (GBP)"),
    ]
    rows: list[tuple[str, str, float, float, str, str, str, float, float, list[float]]] = []
    yahoo_range, interval, period_label = market_config(range_code)

    for symbol, display_symbol, label in stocks:
        try:
            payload = fetch_json(
                f"https://query1.finance.yahoo.com/v8/finance/chart/{urllib.parse.quote(symbol)}?range={yahoo_range}&interval={interval}"
            )
            result = payload["chart"]["result"][0]
            closes = [
                point
                for point in result["indicators"]["quote"][0]["close"]
                if point is not None
            ]
            if not closes:
                raise ValueError("empty price series")
            price = float(result["meta"].get("regularMarketPrice") or closes[-1])
            previous = float(result["meta"].get("chartPreviousClose") or closes[0] or price)
            change_pct = ((price - previous) / previous * 100.0) if previous else 0.0
            timestamps = result.get("timestamp") or []
            start_label = ""
            end_label = ""
            if timestamps:
                start_label = datetime.fromtimestamp(timestamps[0], tz=timezone.utc).strftime("%d %b %Y")
                end_label = datetime.fromtimestamp(timestamps[-1], tz=timezone.utc).strftime("%d %b %Y")
            trimmed = closes[-120:]
            rows.append(
                (
                    display_symbol,
                    label,
                    price,
                    change_pct,
                    period_label,
                    start_label,
                    end_label,
                    min(trimmed),
                    max(trimmed),
                    trimmed,
                )
            )
        except Exception:
            fallback = fallback_series(symbol)
            rows.append(
                (
                    display_symbol,
                    label,
                    0.0,
                    0.0,
                    period_label,
                    "",
                    "",
                    min(fallback),
                    max(fallback),
                    fallback,
                )
            )

    return rows


@dataclass
class Headline:
    title: str
    summary: str
    published: str
    link: str


def fetch_headlines() -> list[Headline]:
    headlines: list[Headline] = []
    try:
        feed = ET.fromstring(fetch_text(NEWS_FEED))
        for item in feed.findall("./channel/item")[:10]:
            headlines.append(
                Headline(
                    title=safe(item.findtext("title", default="")),
                    summary=safe(item.findtext("description", default="")),
                    published=safe(item.findtext("pubDate", default="")),
                    link=safe(item.findtext("link", default="")),
                )
            )
    except Exception:
        headlines.append(
            Headline(
                title="BBC headlines unavailable right now",
                summary="Press `r` later to try again.",
                published="",
                link="",
            )
        )
    return headlines


def fetch_space_headlines() -> list[Headline]:
    headlines: list[Headline] = []
    try:
        payload = fetch_json(SPACE_NEWS_API)
        for item in payload.get("results", [])[:6]:
            site = safe(item.get("news_site", ""))
            published = safe(item.get("published_at", ""))
            headlines.append(
                Headline(
                    title=safe(item.get("title", "")),
                    summary=safe(item.get("summary", "")),
                    published=safe(f"{site} | {published}" if site else published),
                    link=safe(item.get("url", "")),
                )
            )
    except Exception:
        headlines.append(
            Headline(
                title="Space news unavailable right now",
                summary="Press `r` later to retry the live feed.",
                published="",
                link="",
            )
        )
    return headlines


@dataclass
class IsaRate:
    provider: str
    product: str
    rate: float
    link: str


@dataclass
class MortgageDeal:
    provider: str
    term: str
    rate: float
    summary: str
    link: str


def add_months(base: date, delta: int) -> date:
    month_index = base.month - 1 + delta
    year = base.year + month_index // 12
    month = month_index % 12 + 1
    return date(year, month, 1)


def inflation_slug(target: date) -> str:
    return target.strftime("%B").lower() + str(target.year)


def extract_script_json_objects(html_text: str) -> list[object]:
    objects: list[object] = []
    for script in re.findall(
        r'<script[^>]*type="application/ld\+json"[^>]*>(.*?)</script>',
        html_text,
        flags=re.S | re.I,
    ):
        try:
            objects.append(json.loads(script))
        except json.JSONDecodeError:
            continue
    return objects


def fetch_latest_inflation() -> tuple[str, str, str, str, str]:
    candidate_deltas = [-2, -1, -3, 0, -4, -5]
    for delta in candidate_deltas:
        target = add_months(TODAY, delta)
        slug = inflation_slug(target)
        try:
            html_text = fetch_text(ONS_INFLATION_BASE.format(slug=slug))
        except Exception:
            continue
        if "Consumer price inflation, UK:" not in html_text:
            continue

        release_match = re.search(
            r"Release date:\s*</span><br/>([^<]+)<br/>", html_text, flags=re.I
        )
        cpih_match = re.search(
            r"CPIH\) rose by ([0-9.]+)% in the 12 months to ([A-Za-z]+ \d{4})",
            html_text,
        )
        cpi_match = re.search(
            r"Consumer Prices Index \(CPI\) rose by ([0-9.]+)% in the 12 months to ([A-Za-z]+ \d{4})",
            html_text,
        )
        summary_match = re.search(
            r"<li>(?:<p>)?(The Consumer Prices Index \(CPI\) rose by .*?)(?:</p>)?</li>",
            html_text,
            flags=re.S,
        )
        if not release_match or not cpih_match or not cpi_match:
            continue

        return (
            safe(release_match.group(1)),
            safe(cpi_match.group(2)),
            safe(cpi_match.group(1)),
            safe(cpih_match.group(1)),
            strip_tags(summary_match.group(1)) if summary_match else "Latest official ONS inflation bulletin loaded.",
        )

    return (
        "ONS bulletin unavailable",
        "",
        "--",
        "--",
        "Could not load the latest official CPI bulletin.",
    )


def find_products_payload(node: object) -> list[dict]:
    if isinstance(node, dict):
        if "products" in node and isinstance(node["products"], dict):
            edges = node["products"].get("edges")
            if isinstance(edges, list):
                rows = []
                for edge in edges:
                    if isinstance(edge, dict):
                        source = edge.get("_source")
                        if isinstance(source, dict):
                            rows.append(source)
                if rows:
                    return rows
        for value in node.values():
            result = find_products_payload(value)
            if result:
                return result
    elif isinstance(node, list):
        for value in node:
            result = find_products_payload(value)
            if result:
                return result
    return []


def parse_money_initial_state(html_text: str) -> dict:
    match = re.search(
        r"window\.__initialState__=(\{.*?\})\s*window\.__experiences__=",
        html_text,
        flags=re.S,
    )
    if not match:
        return {}
    try:
        return json.loads(match.group(1))
    except json.JSONDecodeError:
        return {}


def fetch_isa_rates(url: str, limit: int) -> list[IsaRate]:
    html_text = fetch_text(url)
    rates: list[IsaRate] = []
    for row in re.finditer(r'<a class="TableRow.*?</a>', html_text, flags=re.S):
        row_html = row.group(0)
        title_match = re.search(r'<h3 class="Rowheader__title">(.*?)</h3>', row_html, flags=re.S)
        rate_match = re.search(
            r'ProductTable__Cell__label">Interest rate</span><div class="ProductTable__Cell__content">(.*?)</div>',
            row_html,
            flags=re.S,
        )
        term_match = re.search(
            r'ProductTable__Cell__label">Term</span><div class="ProductTable__Cell__content">(.*?)</div>',
            row_html,
            flags=re.S,
        )
        if not title_match or not rate_match:
            continue
        rate_number_match = re.search(r"([0-9.]+)%", strip_tags(rate_match.group(1)))
        if not rate_number_match:
            continue
        title = strip_tags(title_match.group(1))
        term = strip_tags(term_match.group(1)) if term_match else ""
        provider = title.split(" ", 1)[0]
        rates.append(
            IsaRate(
                provider=safe(provider),
                product=safe(title if not term else f"{title} [{term}]"),
                rate=float(rate_number_match.group(1)),
                link=safe(url),
            )
        )
        if len(rates) == limit:
            break
    return rates


def fetch_business_headlines() -> list[Headline]:
    headlines: list[Headline] = []
    try:
        feed = ET.fromstring(fetch_text(BUSINESS_FEED))
        for item in feed.findall("./channel/item")[:3]:
            headlines.append(
                Headline(
                    title=safe(item.findtext("title", default="")),
                    summary=safe(item.findtext("description", default="")),
                    published=safe(item.findtext("pubDate", default="")),
                    link=safe(item.findtext("link", default="")),
                )
            )
    except Exception:
        pass
    return headlines


def fetch_mortgage_deals() -> list[MortgageDeal]:
    html_text = fetch_text(MORTGAGE_ROUNDUP_URL)
    deals: list[MortgageDeal] = []
    seen_terms: set[str] = set()

    for match in re.finditer(r'<li class="provider-directory-item.*?</li>', html_text, flags=re.S):
        row_html = match.group(0)
        provider_match = re.search(
            r'<div class="provider-name">\s*<strong>(.*?)</strong>',
            row_html,
            flags=re.S,
        )
        rate_match = re.search(r"Rate:\s*</strong>\s*([^<]+)", row_html, flags=re.I)
        term_match = re.search(r"Initial period:\s*</strong>\s*([^<]+)", row_html, flags=re.I)
        link_match = re.search(r'href="([^"]+)"', row_html)
        if not provider_match or not rate_match or not term_match or not link_match:
            continue

        provider = strip_tags(provider_match.group(1))
        rate_text = strip_tags(rate_match.group(1))
        term = strip_tags(term_match.group(1)).replace("\xa0", " ")
        link = html.unescape(link_match.group(1))
        rate_number = re.search(r"([0-9.]+)%", rate_text)
        if not provider or not term or not rate_number:
            continue

        term_key_match = re.search(r"\b(1|2|3|5)\s*years?\b", term.lower())
        if not term_key_match:
            continue
        term_key = f"{term_key_match.group(1)}Y"
        if term_key in seen_terms:
            continue

        summary_parts = []
        fee_match = re.search(r"Product fee:\s*</strong>\s*([^<]+)", row_html, flags=re.I)
        ltv_match = re.search(
            r"Maximum loan-to-value:\s*</strong>\s*([^<]+)", row_html, flags=re.I
        )
        summary_parts.append(rate_text)
        if fee_match:
            summary_parts.append(f"Fee {strip_tags(fee_match.group(1))}")
        if ltv_match:
            summary_parts.append(f"LTV {strip_tags(ltv_match.group(1))}")

        deals.append(
            MortgageDeal(
                provider=safe(provider),
                term=term_key,
                rate=float(rate_number.group(1)),
                summary=safe(" | ".join(summary_parts)),
                link=safe(link),
            )
        )
        seen_terms.add(term_key)
        if len(deals) == 4:
            break

    return deals


def fetch_space_data() -> tuple[int, str, float, float, float, float, str, float]:
    payload = fetch_json("https://api.wheretheiss.at/v1/satellites/25544")
    timestamp_value = int(payload.get("timestamp") or 0)
    timestamp = datetime.fromtimestamp(timestamp_value, tz=timezone.utc).strftime(
        "%Y-%m-%d %H:%M GMT"
    )
    return (
        timestamp_value,
        safe(timestamp),
        float(payload.get("latitude") or 0.0),
        float(payload.get("longitude") or 0.0),
        float(payload.get("altitude") or 0.0),
        float(payload.get("velocity") or 0.0),
        safe(payload.get("visibility") or "unknown"),
        float(payload.get("footprint") or 0.0),
    )


def fetch_economy_data() -> tuple[str, str, str, str, str, list[IsaRate], list[IsaRate], list[MortgageDeal], list[Headline]]:
    inflation = fetch_latest_inflation()
    easy_rates = fetch_isa_rates(ISA_EASY_RESULTS, 2)
    fixed_rates = fetch_isa_rates(ISA_FIXED_RESULTS, 2)
    mortgages = fetch_mortgage_deals()
    business = fetch_business_headlines()
    return inflation + (easy_rates, fixed_rates, mortgages, business)


def fetch_article_detail(link: str) -> tuple[str, str, str, str, str, list[str]]:
    html_text = fetch_text(link)
    ld_json = parse_ld_json(html_text)
    title = (
        safe(ld_json.get("headline"))
        or parse_meta(html_text, "og:title")
        or parse_meta(html_text, "twitter:title")
        or "BBC News"
    )
    summary = (
        safe(ld_json.get("description"))
        or parse_meta(html_text, "description")
        or parse_meta(html_text, "og:description")
    )
    published = safe(ld_json.get("datePublished"))
    if not published:
        published = safe(parse_meta(html_text, "article:published_time") or parse_meta(html_text, "og:published_time"))
    authors = ld_json.get("author") or []
    if isinstance(authors, dict):
        authors = [authors]
    byline = ", ".join(
        safe(author.get("name"))
        for author in authors
        if isinstance(author, dict) and author.get("name")
    )
    if not byline:
        byline = safe(
            parse_meta(html_text, "author")
            or parse_meta(html_text, "cXenseParse:author")
            or "Source article"
        )

    paragraphs: list[str] = []
    seen: set[str] = set()

    def maybe_add_paragraph(text: str) -> bool:
        cleaned = safe(text)
        if len(cleaned) < 70:
            return False
        if cleaned in seen:
            return False
        lowered = cleaned.lower()
        if any(
            noise in lowered
            for noise in (
                "sign up",
                "newsletter",
                "copyright",
                "follow bbc",
                "more on this story",
                "top stories",
                "all rights reserved",
                "read more:",
            )
        ):
            return False
        seen.add(cleaned)
        paragraphs.append(cleaned)
        return True

    for match in re.finditer(r'"text":"((?:\\.|[^"])*)"', html_text):
        raw = match.group(1)
        try:
            text = json.loads(f'"{raw}"')
        except json.JSONDecodeError:
            continue
        maybe_add_paragraph(text)
        if len(paragraphs) == 8:
            break

    if len(paragraphs) < 8:
        for match in re.finditer(r"<p[^>]*>(.*?)</p>", html_text, flags=re.S | re.I):
            maybe_add_paragraph(strip_tags(match.group(1)))
            if len(paragraphs) == 8:
                break

    if not paragraphs and summary:
        paragraphs.append(summary)

    return title, summary, published, byline, safe(link), paragraphs


def football_page(path: str) -> str:
    return fetch_text(f"{FOOTBALL_WEB_PAGES}/{path.lstrip('/')}")


def normalize_match_path(path: str) -> str:
    if path.startswith("http://") or path.startswith("https://"):
        return urllib.parse.urlparse(path).path.lstrip("/")
    return path.lstrip("/")


def parse_table_rows(html_text: str) -> list[tuple[int, str, int, int, int, int, int, int, str]]:
    table_match = re.search(
        r'<table class="table exportable table-hover league-table">(.*?)</table>',
        html_text,
        flags=re.S,
    )
    if not table_match:
        return []

    rows = []
    for index, match in enumerate(
        re.finditer(r'<tr[^>]+data-href="([^"]+)"[^>]*>(.*?)</tr>', table_match.group(1), flags=re.S),
        start=1,
    ):
        slug = safe(match.group(1))
        row_html = match.group(2)
        cells = [strip_tags(cell) for cell in re.findall(r"<td[^>]*>(.*?)</td>", row_html, flags=re.S)]
        if len(cells) < 11:
            continue
        team = cells[2]
        numeric = cells[-8:]
        try:
            played = int(numeric[0])
            won = int(numeric[1])
            drawn = int(numeric[2])
            lost = int(numeric[3])
            goals_for = int(numeric[4])
            goals_against = int(numeric[5])
            points = int(numeric[7])
        except ValueError:
            continue
        rows.append((index, team, played, won, drawn, lost, goals_for - goals_against, points, slug))
    return rows


def parse_match_rows(html_text: str) -> list[tuple[str, str, str]]:
    rows = []
    table_match = re.search(r"<h3>.*?Today's Fixtures and Results.*?</h3>(.*?)<p class=\"view-all\">", html_text, flags=re.S)
    if not table_match:
        return rows

    for match in re.finditer(r'<tr[^>]+data-href="match/[^"]+"[^>]*>(.*?)</tr>', table_match.group(1), flags=re.S):
        row_html = match.group(0)
        cells = [strip_tags(cell) for cell in re.findall(r"<td[^>]*>(.*?)</td>", row_html, flags=re.S)]
        if len(cells) < 5:
            continue
        when = cells[0]
        status = cells[1]
        home_match = re.search(r'class="team home-team"[^>]+data-export="([^"]+)"', row_html)
        away_match = re.search(r'class="team away-team"[^>]+data-export="([^"]+)"', row_html)
        home = safe(home_match.group(1)) if home_match else cells[2]
        away = safe(away_match.group(1)) if away_match else cells[-1]
        if 'class="score home-score"' in row_html and 'class="score away-score"' in row_html and len(cells) >= 6:
            summary = f"{home} {cells[3]}-{cells[4]} {away}"
        else:
            summary = f"{home} v {away}"
        rows.append((status, when, summary))
    return rows


def fetch_league_overview(
    league_slug: str,
) -> tuple[str, list[tuple[int, str, int, int, int, int, int, int, str]], list[tuple[str, str, str]]]:
    page_key = TODAY.strftime("%Y%m%d")
    html_text = football_page(f"{league_slug}/{page_key}")
    snapshot = TODAY.strftime("%A %d %B %Y")
    return snapshot, parse_table_rows(html_text), parse_match_rows(html_text)


def league_page_for(day: date) -> tuple[str, str]:
    return day.strftime("%Y%m%d"), day.strftime("%A %d %B %Y")


def find_next_league_matchday(league_slug: str, max_lookahead_days: int = 7) -> str:
    for day_offset in range(1, max_lookahead_days + 1):
        target_day = TODAY + timedelta(days=day_offset)
        page_key, snapshot = league_page_for(target_day)
        try:
            html_text = football_page(f"{league_slug}/{page_key}")
        except Exception:
            return ""
        if parse_match_rows(html_text):
            return snapshot
    return ""


def detect_coventry_league() -> tuple[str, str]:
    for league_slug, league_name in FOOTBALL_LEAGUES:
        try:
            _, table_rows, _ = fetch_league_overview(league_slug)
        except Exception:
            continue
        if any(row[1].lower() == "coventry city" for row in table_rows):
            return league_slug, league_name
    return "championship", "Championship"


def parse_form_rows(
    html_text: str, slug: str, fallback_name: str
) -> tuple[str, list[tuple[str, str, str, str, bool, str, str, str]]]:
    rows = []
    for match in re.finditer(r'<tr[^>]+data-href="match/[^"]+"[^>]*>(.*?)</tr>', html_text, flags=re.S):
        row_html = match.group(0)
        cells = [strip_tags(cell) for cell in re.findall(r"<td[^>]*>(.*?)</td>", row_html, flags=re.S)]
        if len(cells) < 5:
            continue
        path_match = re.search(r'data-href="([^"]+)"', row_html)
        title_match = re.search(r'title="([^"]+)"', row_html)
        title = safe(html.unescape(title_match.group(1))) if title_match else ""
        row_date = cells[0]
        venue = cells[1]
        opponent = cells[2]
        competition = cells[3]
        ko_score = cells[4]
        attendance = cells[5] if len(cells) >= 6 else ""
        scorers = cells[6] if len(cells) >= 7 else ""
        rows.append(
            (
                row_date,
                venue,
                opponent,
                competition,
                ko_score,
                title,
                safe(path_match.group(1)) if path_match else "",
                attendance,
                scorers,
            )
        )

    parsed: list[tuple[date, str, str, str, str, str, str, str, str]] = []
    for row_date, venue, opponent, competition, ko_score, title, match_path, attendance, scorers in rows:
        date_match = re.search(r"(\d{1,2}) ([A-Z][a-z]{2})", row_date)
        if not date_match:
            continue
        try:
            parsed_date = datetime.strptime(
                f"{date_match.group(1)} {date_match.group(2)} {TODAY.year}", "%d %b %Y"
            ).date()
        except ValueError:
            continue
        if parsed_date > TODAY and TODAY.month == 12 and date_match.group(2) == "Jan":
            parsed_date = date(parsed_date.year + 1, parsed_date.month, parsed_date.day)
        if parsed_date < TODAY and TODAY.month == 1 and date_match.group(2) == "Dec":
            parsed_date = date(parsed_date.year - 1, parsed_date.month, parsed_date.day)
        parsed.append(
            (
                parsed_date,
                row_date,
                venue,
                opponent,
                competition,
                ko_score,
                title,
                match_path,
                attendance,
                scorers,
            )
        )

    season_matches = []
    form_window = []
    for parsed_date, row_date, venue, opponent, competition, ko_score, title, match_path, attendance, scorers in parsed:
        home_team = fallback_name if venue == "H" else opponent
        away_team = opponent if venue == "H" else fallback_name
        is_non_league = "championship" not in competition.lower()
        score_match = re.search(r"(\d+)\s*-\s*(\d+)", title)
        if score_match:
            home_score = int(score_match.group(1))
            away_score = int(score_match.group(2))
            team_score, opp_score = (home_score, away_score) if venue == "H" else (away_score, home_score)
            result = "W" if team_score > opp_score else "D" if team_score == opp_score else "L"
            summary = f"{home_team} {home_score}-{away_score} {away_team}"
            season_matches.append(
                (
                    row_date,
                    summary,
                    result,
                    competition,
                    is_non_league,
                    match_path,
                    attendance,
                    scorers,
                )
            )
            form_window.append(result)
        else:
            kickoff_match = re.search(r"(\d{1,2}(?:\.\d{2})?(?:am|pm))", ko_score, flags=re.I)
            kickoff = kickoff_match.group(1) if kickoff_match else "TBC"
            summary = f"{home_team} v {away_team}"
            season_matches.append(
                (
                    row_date,
                    summary,
                    kickoff,
                    competition,
                    is_non_league,
                    match_path,
                    attendance,
                    scorers,
                )
            )

    recent = form_window[-5:]
    form = " ".join(recent) if recent else "No completed games found"
    return form, season_matches


def fetch_match_detail_data(
    match_path: str,
) -> tuple[
    str,
    str,
    str,
    str,
    str,
    str,
    str,
    list[str],
    list[str],
    list[str],
    list[str],
    tuple[str, str, list[str], list[str]],
    tuple[str, str, list[str], list[str]],
]:
    html_text = football_page(normalize_match_path(match_path))

    title_match = re.search(r"<h2>(.*?)</h2>", html_text, flags=re.S)
    title = strip_tags(title_match.group(1)) if title_match else "Match detail unavailable"

    date_match = re.search(r'<p class="match-heading" id="fwp-heading">(.*?)</p>', html_text, flags=re.S)
    date_label = strip_tags(date_match.group(1)) if date_match else ""

    competition = ""
    kickoff = ""
    venue = ""
    attendance = ""
    referee = ""
    info_match = re.search(r'<li class="info">(.*?)</li>', html_text, flags=re.S)
    if info_match:
        info_parts = [
            strip_tags(part)
            for part in re.split(r"<br\s*/?>", info_match.group(1), flags=re.I)
        ]
        info_parts = [part for part in info_parts if part]
        if info_parts:
            competition = info_parts[0]
        for part in info_parts[1:]:
            lower = part.lower()
            if lower.startswith("kick-off:"):
                kickoff = part.split(":", 1)[1].strip()
            elif lower.startswith("venue:"):
                venue = part.split(":", 1)[1].strip()
            elif lower.startswith("attendance:"):
                attendance = part.split(":", 1)[1].strip()
            elif lower.startswith("referee:"):
                referee = part.split(":", 1)[1].strip()

    scorers: list[str] = []
    bookings: list[str] = []
    dismissals: list[str] = []
    notes: list[str] = []
    events_match = re.search(r'<ul class="match-events[^"]*">(.*?)</ul>', html_text, flags=re.S)
    if events_match:
        for item_html in re.findall(r"<li[^>]*>(.*?)</li>", events_match.group(1), flags=re.S):
            event_text = strip_tags(item_html)
            if not event_text:
                continue
            lower = event_text.lower()
            if " scores" in lower or " scored" in lower or " own goal" in lower:
                scorers.append(event_text)
            elif "cautioned" in lower or "booked" in lower:
                bookings.append(event_text)
            elif "sent off" in lower or "dismissed" in lower or "red card" in lower:
                dismissals.append(event_text)
            else:
                notes.append(event_text)

    home_lineup = parse_lineup_block(html_text, "home")
    away_lineup = parse_lineup_block(html_text, "away")

    return (
        title,
        date_label,
        competition,
        kickoff,
        venue,
        attendance,
        referee,
        scorers,
        bookings,
        dismissals,
        notes,
        home_lineup,
        away_lineup,
    )


def parse_lineup_block(html_text: str, side: str) -> tuple[str, str, list[str], list[str]]:
    block_match = re.search(
        rf'<div class="[^"]*{side}-line-up[^"]*">(.*?)</div>',
        html_text,
        flags=re.S,
    )
    if not block_match:
        return "", "", [], []

    block_html = block_match.group(1)
    team_match = re.search(r'<p class="match-heading">(.*?)</p>', block_html, flags=re.S)
    team_name = strip_tags(team_match.group(1)) if team_match else side.title()

    manager = ""
    manager_match = re.search(r'Manager:\s*</span>\s*([^<]+)', block_html, flags=re.I)
    if manager_match:
        manager = safe(html.unescape(manager_match.group(1)))

    list_match = re.search(r'<ul class="match-line-up">(.*?)</ul>', block_html, flags=re.S)
    if not list_match:
        return team_name, manager, [], []

    entries = []
    for item_html in re.findall(r'<li([^>]*)>(.*?)</li>', list_match.group(1), flags=re.S):
        attrs, body = item_html
        if "not-found" in attrs:
            continue
        name_match = re.search(r'<span class="player"[^>]*>(.*?)</span>', body, flags=re.S)
        if not name_match:
            continue
        player_name = safe(html.unescape(name_match.group(1)))
        if not player_name:
            continue
        entries.append((player_name, "sub-on" in body))

    starters = [name for name, is_sub_on in entries[:11] if not is_sub_on]
    substitutes = [name for name, is_sub_on in entries[11:] if name]
    for name, is_sub_on in entries[:11]:
        if is_sub_on and name not in substitutes:
            substitutes.append(name)
    return team_name, manager, starters, substitutes


def detect_cricket() -> tuple[str, str, str]:
    try:
        payload = fetch_json("https://www.thesportsdb.com/api/v1/json/123/eventsday.php?d=" + TODAY.isoformat() + "&s=Cricket")
        events = payload.get("events") or []
        for event in events:
            home = safe(event.get("strHomeTeam"))
            away = safe(event.get("strAwayTeam"))
            title = safe(event.get("strEvent"))
            if "england" not in f"{home} {away} {title}".lower():
                continue
            status = safe(event.get("strStatus") or "Scheduled")
            summary = f"{home} vs {away}" if home and away else title
            detail = safe(event.get("strVenue") or event.get("strLeague") or "England match detected")
            return status, summary, detail
    except Exception:
        pass

    return (
        "Idle",
        "No live England cricket match found",
        "The helper checked today's cricket fixtures and did not find England playing right now.",
    )


def jolpica(path: str) -> dict:
    url = f"{JOLPICA_BASE}/{path.lstrip('/')}"
    return fetch_json_cached(url, "jolpica", JOLPICA_CACHE_TTL_SECONDS)


def jolpica_all(path: str, limit: int = 1000) -> dict:
    separator = "&" if "?" in path else "?"
    url = f"{JOLPICA_BASE}/{path.lstrip('/')}{separator}limit={limit}"
    return fetch_json_cached(url, "jolpica", JOLPICA_CACHE_TTL_SECONDS)


def parse_iso_gmt(day: str, clock: str | None) -> str:
    if not day:
        return "TBC"
    time_part = clock or "00:00:00Z"
    dt = datetime.fromisoformat(f"{day}T{time_part.replace('Z', '+00:00')}")
    return dt.astimezone(timezone.utc).strftime("%Y-%m-%d %H:%M GMT")


def fetch_f1_data() -> tuple[str, list[tuple[int, str, str, int]], list[tuple[int, str, int]], list[tuple[int, str, str, str, str, str]], list[tuple[int, str, str, str]]]:
    drivers_payload = jolpica("2026/drivers.json")
    teams_payload = jolpica("2026/constructors.json")
    driver_standings_payload = jolpica("2026/driverStandings.json")
    team_standings_payload = jolpica("2026/constructorStandings.json")
    races_payload = jolpica("2026.json")
    results_payload = jolpica_all("2026/results.json")
    sprint_payload = jolpica_all("2026/sprint.json")

    standings_table = driver_standings_payload["MRData"]["StandingsTable"]
    current_round = safe(standings_table.get("round") or "0")
    driver_standings = standings_table.get("StandingsLists", [{}])[0].get("DriverStandings", [])
    constructor_standings = (
        team_standings_payload["MRData"]["StandingsTable"]
        .get("StandingsLists", [{}])[0]
        .get("ConstructorStandings", [])
    )

    driver_standings_map: dict[str, tuple[int, int, str]] = {}
    for entry in driver_standings:
        driver_standings_map[safe(entry["Driver"]["driverId"])] = (
            int(entry["position"]),
            int(float(entry["points"])),
            safe(entry["Constructors"][0]["name"]),
        )

    constructor_standings_map: dict[str, tuple[int, int]] = {}
    for entry in constructor_standings:
        constructor_standings_map[safe(entry["Constructor"]["constructorId"])] = (
            int(entry["position"]),
            int(float(entry["points"])),
        )

    latest_driver_teams: dict[str, str] = {}
    for race in results_payload["MRData"]["RaceTable"]["Races"]:
        for entry in race.get("Results") or []:
            latest_driver_teams[safe(entry["Driver"]["driverId"])] = f1_constructor_name(entry)

    driver_rows = []
    unranked_drivers = []
    for driver in drivers_payload["MRData"]["DriverTable"]["Drivers"]:
        driver_id = safe(driver["driverId"])
        driver_name = safe(f"{driver['givenName']} {driver['familyName']}")
        if driver_id in driver_standings_map:
            position, points, team_name = driver_standings_map[driver_id]
            driver_rows.append((driver_id, position, driver_name, team_name, points))
        else:
            unranked_drivers.append(
                (
                    driver_id,
                    driver_name,
                    latest_driver_teams.get(driver_id, ""),
                )
            )
    driver_rows.sort(key=lambda item: item[1])
    next_driver_position = len(driver_rows) + 1
    for driver_id, driver_name, team_name in sorted(unranked_drivers, key=lambda item: item[1]):
        driver_rows.append((driver_id, next_driver_position, driver_name, team_name, 0))
        next_driver_position += 1

    team_rows = []
    unranked_constructors = []
    for constructor in teams_payload["MRData"]["ConstructorTable"]["Constructors"]:
        constructor_id = safe(constructor["constructorId"])
        constructor_name = safe(constructor["name"])
        if constructor_id in constructor_standings_map:
            position, points = constructor_standings_map[constructor_id]
            team_rows.append((constructor_id, position, constructor_name, points))
        else:
            unranked_constructors.append((constructor_id, constructor_name))
    team_rows.sort(key=lambda item: item[1])
    next_constructor_position = len(team_rows) + 1
    for constructor_id, constructor_name in sorted(unranked_constructors, key=lambda item: item[1]):
        team_rows.append((constructor_id, next_constructor_position, constructor_name, 0))
        next_constructor_position += 1

    completed_races = []
    for race in results_payload["MRData"]["RaceTable"]["Races"]:
        results = race.get("Results") or []
        if len(results) < 3:
            continue
        winner = results[0]
        podium = " / ".join(
            safe(f"{item['Driver']['familyName']} P{item['position']}")
            for item in results[:3]
        )
        completed_races.append(
            (
                int(race["round"]),
                safe(race["raceName"]),
                parse_iso_gmt(race["date"], race.get("time")),
                safe(f"{winner['Driver']['givenName']} {winner['Driver']['familyName']}"),
                safe(winner["Constructor"]["name"]),
                podium,
            )
        )

    upcoming_races = []
    for race in races_payload["MRData"]["RaceTable"]["Races"]:
        race_dt = datetime.fromisoformat(f"{race['date']}T{(race.get('time') or '00:00:00Z').replace('Z', '+00:00')}").date()
        if race_dt < TODAY:
            continue
        upcoming_races.append(
            (
                int(race["round"]),
                safe(race["raceName"]),
                parse_iso_gmt(race["date"], race.get("time")),
                parse_iso_gmt(race.get("Qualifying", {}).get("date", race["date"]), race.get("Qualifying", {}).get("time")),
            )
        )

    return current_round, driver_rows, team_rows, completed_races, upcoming_races


def first_race_from_payload(payload: dict) -> dict:
    races = payload.get("MRData", {}).get("RaceTable", {}).get("Races") or []
    return races[0] if races else {}


def f1_driver_name(entry: dict) -> str:
    driver = entry.get("Driver", {})
    return safe(f"{driver.get('givenName', '')} {driver.get('familyName', '')}")


def f1_constructor_name(entry: dict) -> str:
    return safe(entry.get("Constructor", {}).get("name", ""))


def f1_classification_finish(entry: dict) -> str:
    return safe((entry.get("Time") or {}).get("time") or entry.get("status") or "")


def f1_position_label(value: str) -> str:
    if not value:
        return "-"
    if value.isdigit():
        return f"P{value}"
    return safe(value)


def find_race_entry(entries: list[dict], race_name: str) -> dict:
    for item in entries:
        if safe(item.get("raceName") or "") == race_name:
            return item
    return {}


def find_driver_entry(entries: list[dict], driver_id: str) -> dict:
    for item in entries:
        if safe(item.get("Driver", {}).get("driverId") or "") == driver_id:
            return item
    return {}


def fetch_f1_participant_detail(
    kind: str,
    participant_id: str,
) -> tuple[str, str, str, int, list[tuple[int, str, str, str, str, str, int]], list[tuple[int, str, str, str, str, str, str, int]]]:
    drivers_payload = jolpica("2026/drivers.json")
    constructors_payload = jolpica("2026/constructors.json")
    driver_standings_payload = jolpica("2026/driverStandings.json")
    constructor_standings_payload = jolpica("2026/constructorStandings.json")
    results_payload = jolpica_all("2026/results.json")
    qualifying_payload = jolpica_all("2026/qualifying.json")
    sprint_payload = jolpica_all("2026/sprint.json")

    result_races = results_payload["MRData"]["RaceTable"]["Races"]
    qualifying_races = qualifying_payload["MRData"]["RaceTable"]["Races"]
    sprint_races = sprint_payload["MRData"]["RaceTable"]["Races"]

    if kind == "driver":
        driver_info = next(
            (
                driver
                for driver in drivers_payload["MRData"]["DriverTable"]["Drivers"]
                if safe(driver["driverId"]) == participant_id
            ),
            None,
        )
        if driver_info is None:
            raise ValueError(f"no F1 driver found for id {participant_id}")

        standings_entry = next(
            (
                entry
                for entry in driver_standings_payload["MRData"]["StandingsTable"]
                .get("StandingsLists", [{}])[0]
                .get("DriverStandings", [])
                if safe(entry["Driver"]["driverId"]) == participant_id
            ),
            None,
        )
        latest_team = ""
        for race in reversed(result_races):
            entry = find_driver_entry(race.get("Results") or [], participant_id)
            if entry:
                latest_team = f1_constructor_name(entry)
                break

        weekends = []
        total_points = int(float(standings_entry["points"])) if standings_entry else 0
        for race in result_races:
            race_result = find_driver_entry(race.get("Results") or [], participant_id)
            if not race_result:
                continue
            qualifying_race = find_race_entry(qualifying_races, safe(race.get("raceName") or ""))
            qualifying_entry = find_driver_entry(qualifying_race.get("QualifyingResults") or [], participant_id)
            sprint_race = find_race_entry(sprint_races, safe(race.get("raceName") or ""))
            sprint_entry = find_driver_entry(sprint_race.get("SprintResults") or [], participant_id)
            weekend_points = int(float(race_result.get("points") or 0)) + int(float(sprint_entry.get("points") or 0))
            weekends.append(
                (
                    int(race.get("round") or 0),
                    safe(race.get("raceName") or ""),
                    f1_position_label(safe(qualifying_entry.get("position") or "")),
                    f1_position_label(safe(sprint_entry.get("position") or "")),
                    safe(race_result.get("grid") or "-"),
                    f1_position_label(safe(race_result.get("positionText") or race_result.get("position") or "")),
                    weekend_points,
                )
            )

        return (
            "driver",
            participant_id,
            safe(f"{driver_info['givenName']} {driver_info['familyName']}"),
            latest_team,
            total_points,
            weekends,
            [],
        )

    constructor_info = next(
        (
            constructor
            for constructor in constructors_payload["MRData"]["ConstructorTable"]["Constructors"]
            if safe(constructor["constructorId"]) == participant_id
        ),
        None,
    )
    if constructor_info is None:
        raise ValueError(f"no F1 constructor found for id {participant_id}")

    standings_entry = next(
        (
            entry
            for entry in constructor_standings_payload["MRData"]["StandingsTable"]
            .get("StandingsLists", [{}])[0]
            .get("ConstructorStandings", [])
            if safe(entry["Constructor"]["constructorId"]) == participant_id
        ),
        None,
    )
    total_points = int(float(standings_entry["points"])) if standings_entry else 0
    constructor_rows = []
    for race in result_races:
        qualifying_race = find_race_entry(qualifying_races, safe(race.get("raceName") or ""))
        sprint_race = find_race_entry(sprint_races, safe(race.get("raceName") or ""))
        matching_results = [
            entry
            for entry in race.get("Results") or []
            if safe(entry["Constructor"]["constructorId"]) == participant_id
        ]
        if not matching_results:
            continue
        for race_result in matching_results:
            driver_id = safe(race_result["Driver"]["driverId"])
            qualifying_entry = find_driver_entry(qualifying_race.get("QualifyingResults") or [], driver_id)
            sprint_entry = find_driver_entry(sprint_race.get("SprintResults") or [], driver_id)
            weekend_points = int(float(race_result.get("points") or 0)) + int(float(sprint_entry.get("points") or 0))
            constructor_rows.append(
                (
                    int(race.get("round") or 0),
                    safe(race.get("raceName") or ""),
                    f1_driver_name(race_result),
                    f1_position_label(safe(qualifying_entry.get("position") or "")),
                    f1_position_label(safe(sprint_entry.get("position") or "")),
                    safe(race_result.get("grid") or "-"),
                    f1_position_label(safe(race_result.get("positionText") or race_result.get("position") or "")),
                    weekend_points,
                )
            )

    return (
        "constructor",
        participant_id,
        safe(constructor_info["name"]),
        "",
        total_points,
        [],
        constructor_rows,
    )


def fetch_f1_race_detail(
    round_number: str,
) -> tuple[
    int,
    str,
    str,
    str,
    str,
    str,
    str,
    str,
    str,
    str,
    str,
    list[tuple[int, str, str, str, str, str]],
    list[tuple[int, str, str, str]],
    list[tuple[int, str, str, str, str, str, str]],
    list[tuple[int, str, str, str, str, str, str]],
]:
    race_payload = jolpica(f"2026/{round_number}.json")
    qualifying_payload = jolpica(f"2026/{round_number}/qualifying.json")
    sprint_payload = jolpica(f"2026/{round_number}/sprint.json")
    results_payload = jolpica(f"2026/{round_number}/results.json")

    race = first_race_from_payload(race_payload)
    if not race:
        raise ValueError(f"no F1 race found for round {round_number}")

    qualifying_race = first_race_from_payload(qualifying_payload) or race
    sprint_race = first_race_from_payload(sprint_payload)
    results_race = first_race_from_payload(results_payload) or race

    qualifying_rows = []
    for entry in qualifying_race.get("QualifyingResults") or []:
        qualifying_rows.append(
            (
                int(entry.get("position") or 0),
                f1_driver_name(entry),
                f1_constructor_name(entry),
                safe(entry.get("Q1") or ""),
                safe(entry.get("Q2") or ""),
                safe(entry.get("Q3") or ""),
            )
        )

    sprint_qualifying_rows = []
    sprint_results = sprint_race.get("SprintResults") or []
    for entry in sorted(sprint_results, key=lambda item: int(item.get("grid") or 999)):
        grid = safe(entry.get("grid") or entry.get("position") or "")
        sprint_qualifying_rows.append(
            (
                int(entry.get("grid") or entry.get("position") or 0),
                f1_driver_name(entry),
                f1_constructor_name(entry),
                grid,
            )
        )

    sprint_rows = []
    for entry in sprint_results:
        sprint_rows.append(
            (
                int(entry.get("position") or 0),
                f1_driver_name(entry),
                f1_constructor_name(entry),
                safe(entry.get("grid") or ""),
                safe(entry.get("laps") or ""),
                f1_classification_finish(entry),
                safe(entry.get("points") or "0"),
            )
        )

    race_rows = []
    for entry in results_race.get("Results") or []:
        race_rows.append(
            (
                int(entry.get("position") or 0),
                f1_driver_name(entry),
                f1_constructor_name(entry),
                safe(entry.get("grid") or ""),
                safe(entry.get("laps") or ""),
                f1_classification_finish(entry),
                safe(entry.get("points") or "0"),
            )
        )

    fastest_lap_driver = ""
    fastest_lap_time = ""
    for entry in results_race.get("Results") or []:
        fastest_lap = entry.get("FastestLap") or {}
        if safe(fastest_lap.get("rank") or "") == "1":
            fastest_lap_driver = f1_driver_name(entry)
            fastest_lap_time = safe((fastest_lap.get("Time") or {}).get("time") or "")
            break

    return (
        int(race.get("round") or 0),
        safe(race.get("raceName") or ""),
        safe(race.get("Circuit", {}).get("circuitName") or ""),
        safe(race.get("Circuit", {}).get("Location", {}).get("locality") or ""),
        safe(race.get("Circuit", {}).get("Location", {}).get("country") or ""),
        parse_iso_gmt(race.get("date") or "", race.get("time")),
        parse_iso_gmt(
            race.get("Qualifying", {}).get("date", race.get("date") or ""),
            race.get("Qualifying", {}).get("time"),
        ),
        parse_iso_gmt(
            race.get("SprintQualifying", {}).get("date") or "",
            race.get("SprintQualifying", {}).get("time"),
        )
        if race.get("SprintQualifying")
        else "",
        parse_iso_gmt(race.get("Sprint", {}).get("date") or "", race.get("Sprint", {}).get("time"))
        if race.get("Sprint")
        else "",
        fastest_lap_driver,
        fastest_lap_time,
        qualifying_rows,
        sprint_qualifying_rows,
        sprint_rows,
        race_rows,
    )


def print_dashboard(range_code: str, league_code: str) -> None:
    print_markets()
    print_headlines_feed()
    print_football()
    print_cricket_feed()
    print_space_feed()
    print_economy_feed()
    print_f1_feed()
    print(f"UPDATED|{safe(datetime.now().strftime('%Y-%m-%d %H:%M:%S'))}")


def print_markets() -> None:
    for market_range in MARKET_RANGES:
        for symbol, label, price, change_pct, period_label, start_label, end_label, low, high, series in fetch_stocks(market_range):
            encoded = ",".join(f"{value:.4f}" for value in series)
            print(
                f"STOCK|{safe(market_range)}|{safe(symbol)}|{safe(label)}|{price:.2f}|{change_pct:.2f}|{safe(period_label)}|{safe(start_label)}|{safe(end_label)}|{low:.4f}|{high:.4f}|{encoded}"
            )


def print_headlines_feed() -> None:
    for headline in fetch_headlines():
        print(
            f"HEADLINE|{safe(headline.title)}|{safe(headline.summary)}|{safe(headline.published)}|{safe(headline.link)}"
        )


def print_football() -> None:
    league_payloads: list[
        tuple[
            str,
            str,
            str,
            str,
            list[tuple[int, str, int, int, int, int, int, int, str]],
            list[tuple[str, str, str]],
        ]
    ] = []
    current_league_slug = "championship"
    current_league_name = "Championship"

    for league_slug, league_name in FOOTBALL_LEAGUES:
        snapshot, table_rows, matches = fetch_league_overview(league_slug)
        next_matchday = find_next_league_matchday(league_slug) if not matches else ""
        league_payloads.append((league_slug, league_name, snapshot, next_matchday, table_rows, matches))
        if any(row[1].lower() == "coventry city" for row in table_rows):
            current_league_slug = league_slug
            current_league_name = league_name

    print(f"LEAGUECURRENT|{safe(current_league_slug)}|{safe(current_league_name)}")
    for league_slug, league_name, snapshot, next_matchday, table_rows, matches in league_payloads:
        print(f"LEAGUE|{safe(league_slug)}|{safe(league_name)}")
        print(f"FOOTDATE|{safe(league_slug)}|{safe(snapshot)}")
        if next_matchday:
            print(f"FOOTNEXT|{safe(league_slug)}|{safe(next_matchday)}")
        for row in table_rows:
            print(
                "TABLE|{league}|{rank}|{team}|{played}|{won}|{drawn}|{lost}|{gd}|{points}|{slug}".format(
                    league=safe(league_slug),
                    rank=row[0],
                    team=safe(row[1]),
                    played=row[2],
                    won=row[3],
                    drawn=row[4],
                    lost=row[5],
                    gd=row[6],
                    points=row[7],
                    slug=safe(row[8]),
                )
            )

        for status, when, summary in matches:
            print(f"MATCH|{safe(league_slug)}|{safe(status)}|{safe(when)}|{safe(summary)}")


def print_cricket_feed() -> None:
    status, summary, detail = detect_cricket()
    print(f"CRICKET|{safe(status)}|{safe(summary)}|{safe(detail)}")


def print_space_feed() -> None:
    try:
        _, timestamp, lat, lon, altitude, velocity, visibility, footprint = fetch_space_data()
        print(
            f"SPACEISS|{safe(timestamp)}|{lat:.4f}|{lon:.4f}|{altitude:.2f}|{velocity:.2f}|{safe(visibility)}|{footprint:.2f}"
        )
        for headline in fetch_space_headlines():
            print(
                f"SPACEHEADLINE|{safe(headline.title)}|{safe(headline.summary)}|{safe(headline.published)}|{safe(headline.link)}"
            )
    except Exception:
        print("SPACEISS|ISS feed unavailable|0|0|0|0|unknown|0")


def print_economy_feed() -> None:
    try:
        release, period, cpi, cpih, summary, easy_rates, fixed_rates, mortgages, business = fetch_economy_data()
        print(f"ECON|{safe(release)}|{safe(period)}|{safe(cpi)}|{safe(cpih)}|{safe(summary)}")
        for rate in easy_rates:
            print(f"ISAEASY|{safe(rate.provider)}|{safe(rate.product)}|{rate.rate:.2f}|{safe(rate.link)}")
        for rate in fixed_rates:
            print(f"ISAFIXED|{safe(rate.provider)}|{safe(rate.product)}|{rate.rate:.2f}|{safe(rate.link)}")
        for mortgage in mortgages:
            print(
                f"MORTGAGE|{safe(mortgage.provider)}|{safe(mortgage.term)}|{mortgage.rate:.2f}|{safe(mortgage.summary)}|{safe(mortgage.link)}"
            )
        for headline in business:
            print(f"BIZ|{safe(headline.title)}|{safe(headline.published)}|{safe(headline.link)}")
    except Exception:
        print("ECON|UK economy feeds unavailable||--|--|Try refreshing in a moment.")


def print_f1_feed() -> None:
    current_round, drivers, teams, completed_races, upcoming_races = fetch_f1_data()
    print(f"F1ROUND|{safe(current_round)}")
    for row in drivers:
        print(f"F1DRIVER|{safe(row[0])}|{row[1]}|{safe(row[2])}|{safe(row[3])}|{row[4]}")
    for row in teams:
        print(f"F1TEAM|{safe(row[0])}|{row[1]}|{safe(row[2])}|{row[3]}")
    for race in completed_races:
        print(
            f"F1RESULT|{race[0]}|{safe(race[1])}|{safe(race[2])}|{safe(race[3])}|{safe(race[4])}|{safe(race[5])}"
        )
    for race in upcoming_races:
        print(f"F1NEXT|{race[0]}|{safe(race[1])}|{safe(race[2])}|{safe(race[3])}")


def print_f1_race_detail(round_number: str) -> None:
    (
        round_value,
        race_name,
        circuit_name,
        locality,
        country,
        race_time_gmt,
        qualifying_time_gmt,
        sprint_qualifying_time_gmt,
        sprint_time_gmt,
        fastest_lap_driver,
        fastest_lap_time,
        qualifying_rows,
        sprint_qualifying_rows,
        sprint_rows,
        race_rows,
    ) = fetch_f1_race_detail(round_number)
    print(
        "F1RACEINFO|{round_value}|{race_name}|{circuit_name}|{locality}|{country}|{race_time_gmt}|{qualifying_time_gmt}|{sprint_qualifying_time_gmt}|{sprint_time_gmt}|{fastest_lap_driver}|{fastest_lap_time}".format(
            round_value=round_value,
            race_name=safe(race_name),
            circuit_name=safe(circuit_name),
            locality=safe(locality),
            country=safe(country),
            race_time_gmt=safe(race_time_gmt),
            qualifying_time_gmt=safe(qualifying_time_gmt),
            sprint_qualifying_time_gmt=safe(sprint_qualifying_time_gmt),
            sprint_time_gmt=safe(sprint_time_gmt),
            fastest_lap_driver=safe(fastest_lap_driver),
            fastest_lap_time=safe(fastest_lap_time),
        )
    )
    for row in qualifying_rows:
        print(
            f"F1QUALI|{row[0]}|{safe(row[1])}|{safe(row[2])}|{safe(row[3])}|{safe(row[4])}|{safe(row[5])}"
        )
    for row in sprint_qualifying_rows:
        print(f"F1SPRINTQUALI|{row[0]}|{safe(row[1])}|{safe(row[2])}|{safe(row[3])}")
    for row in sprint_rows:
        print(
            f"F1SPRINT|{row[0]}|{safe(row[1])}|{safe(row[2])}|{safe(row[3])}|{safe(row[4])}|{safe(row[5])}|{safe(row[6])}"
        )
    for row in race_rows:
        print(
            f"F1RACERESULT|{row[0]}|{safe(row[1])}|{safe(row[2])}|{safe(row[3])}|{safe(row[4])}|{safe(row[5])}|{safe(row[6])}"
        )


def print_f1_participant_detail(kind: str, participant_id: str) -> None:
    info_kind, info_id, name, subtitle, points, driver_rows, constructor_rows = fetch_f1_participant_detail(
        kind, participant_id
    )
    print(f"F1PINFO|{safe(info_kind)}|{safe(info_id)}|{safe(name)}|{safe(subtitle)}|{points}")
    for row in driver_rows:
        print(
            f"F1PDRIVER|{row[0]}|{safe(row[1])}|{safe(row[2])}|{safe(row[3])}|{safe(row[4])}|{safe(row[5])}|{row[6]}"
        )
    for row in constructor_rows:
        print(
            f"F1PCON|{row[0]}|{safe(row[1])}|{safe(row[2])}|{safe(row[3])}|{safe(row[4])}|{safe(row[5])}|{safe(row[6])}|{row[7]}"
        )


def print_team(team_slug: str, team_name: str) -> None:
    html_text = football_page(f"{team_slug}/fixtures-results")
    form, season_matches = parse_form_rows(html_text, team_slug, team_name)
    print(f"TEAM|{safe(slugify_label(team_slug) if team_name == team_slug else team_name)}|{safe(form)}")
    for when, summary, marker, competition, is_non_league, match_path, attendance, scorers in season_matches:
        result = marker if marker in {"W", "D", "L"} else ""
        status = "FT" if result else marker
        print(
            "GAME|{when}|{summary}|{result}|{status}|{competition}|{is_non_league}|{match_path}|{attendance}|{scorers}".format(
                when=safe(when),
                summary=safe(summary),
                result=safe(result),
                status=safe(status),
                competition=safe(competition),
                is_non_league='1' if is_non_league else '0',
                match_path=safe(match_path),
                attendance=safe(attendance),
                scorers=safe(scorers),
            )
        )


def print_match_detail(match_path: str) -> None:
    (
        title,
        date_label,
        competition,
        kickoff,
        venue,
        attendance,
        referee,
        scorers,
        bookings,
        dismissals,
        notes,
        home_lineup,
        away_lineup,
    ) = fetch_match_detail_data(match_path)
    print(
        f"MINFO|{safe(title)}|{safe(date_label)}|{safe(competition)}|{safe(kickoff)}|{safe(venue)}|{safe(attendance)}|{safe(referee)}"
    )
    for item in scorers:
        print(f"MSCORER|{safe(item)}")
    for item in bookings:
        print(f"MBOOK|{safe(item)}")
    for item in dismissals:
        print(f"MSEND|{safe(item)}")
    for item in notes:
        print(f"MNOTE|{safe(item)}")
    for side, lineup in (("home", home_lineup), ("away", away_lineup)):
        team_name, manager, starters, substitutes = lineup
        for player in starters:
            print(f"MLINEUP|{side}|{safe(team_name)}|{safe(manager)}|{safe(player)}")
        for player in substitutes:
            print(f"MSUB|{side}|{safe(team_name)}|{safe(manager)}|{safe(player)}")


def print_article(link: str) -> None:
    title, summary, published, byline, final_link, paragraphs = fetch_article_detail(link)
    print(
        f"ARTICLE|{safe(title)}|{safe(summary)}|{safe(published)}|{safe(byline)}|{safe(final_link)}"
    )
    for paragraph in paragraphs:
        print(f"PARA|{safe(paragraph)}")


def print_iss() -> None:
    current_ts, timestamp, lat, lon, altitude, velocity, visibility, footprint = fetch_space_data()
    print(
        f"SPACEISS|{safe(timestamp)}|{lat:.4f}|{lon:.4f}|{altitude:.2f}|{velocity:.2f}|{safe(visibility)}|{footprint:.2f}"
    )
    print_iss_orbit_from_timestamp(current_ts)


def print_iss_live() -> None:
    _, timestamp, lat, lon, altitude, velocity, visibility, footprint = fetch_space_data()
    print(
        f"SPACEISS|{safe(timestamp)}|{lat:.4f}|{lon:.4f}|{altitude:.2f}|{velocity:.2f}|{safe(visibility)}|{footprint:.2f}"
    )


def print_iss_orbit_from_timestamp(current_ts: int) -> None:
    offsets = list(range(0, 5401, 120))
    timestamps = [current_ts + offset for offset in offsets]
    for index in range(0, len(timestamps), 24):
        chunk = timestamps[index : index + 24]
        positions = fetch_json(
            "https://api.wheretheiss.at/v1/satellites/25544/positions?timestamps={timestamps}&units=kilometers".format(
                timestamps=",".join(str(value) for value in chunk)
            )
        )
        if not isinstance(positions, list):
            raise ValueError("unexpected ISS positions payload")
        for point in positions:
            print(
                "SPACEPOINT|{timestamp}|{lon:.4f}|{lat:.4f}".format(
                    timestamp=int(point.get("timestamp") or 0),
                    lon=float(point.get("longitude") or 0.0),
                    lat=float(point.get("latitude") or 0.0),
                )
            )


def print_iss_orbit() -> None:
    current_ts, _, _, _, _, _, _, _ = fetch_space_data()
    print_iss_orbit_from_timestamp(current_ts)


def main(argv: list[str]) -> int:
    if len(argv) < 2:
        print(
            "usage: fetch_data.py dashboard | markets | headlines | football | cricket | space | economy | f1 | f1race <round> | f1participant <driver|constructor> <id> | team <slug> <team_name> | match <path> | news <url> | iss | isslive | issorbit",
            file=sys.stderr,
        )
        return 2

    command = argv[1]
    try:
        if command == "dashboard":
            print_dashboard(argv[2] if len(argv) >= 3 else "1W", argv[3] if len(argv) >= 4 else "auto")
            return 0
        if command == "markets":
            print_markets()
            print(f"UPDATED|{safe(datetime.now().strftime('%Y-%m-%d %H:%M:%S'))}")
            return 0
        if command == "headlines":
            print_headlines_feed()
            print(f"UPDATED|{safe(datetime.now().strftime('%Y-%m-%d %H:%M:%S'))}")
            return 0
        if command == "football":
            print_football()
            print(f"UPDATED|{safe(datetime.now().strftime('%Y-%m-%d %H:%M:%S'))}")
            return 0
        if command == "cricket":
            print_cricket_feed()
            print(f"UPDATED|{safe(datetime.now().strftime('%Y-%m-%d %H:%M:%S'))}")
            return 0
        if command == "space":
            print_space_feed()
            print(f"UPDATED|{safe(datetime.now().strftime('%Y-%m-%d %H:%M:%S'))}")
            return 0
        if command == "economy":
            print_economy_feed()
            print(f"UPDATED|{safe(datetime.now().strftime('%Y-%m-%d %H:%M:%S'))}")
            return 0
        if command == "f1":
            print_f1_feed()
            print(f"UPDATED|{safe(datetime.now().strftime('%Y-%m-%d %H:%M:%S'))}")
            return 0
        if command == "f1race" and len(argv) >= 3:
            print_f1_race_detail(argv[2])
            return 0
        if command == "f1participant" and len(argv) >= 4:
            print_f1_participant_detail(argv[2], argv[3])
            return 0
        if command == "team" and len(argv) >= 4:
            print_team(argv[2], argv[3])
            return 0
        if command == "match" and len(argv) >= 3:
            print_match_detail(argv[2])
            return 0
        if command == "news" and len(argv) >= 3:
            print_article(argv[2])
            return 0
        if command == "iss":
            print_iss()
            return 0
        if command == "isslive":
            print_iss_live()
            return 0
        if command == "issorbit":
            print_iss_orbit()
            return 0
        print("invalid arguments", file=sys.stderr)
        return 2
    except urllib.error.URLError as error:
        print(f"network error: {error.reason}", file=sys.stderr)
        return 1
    except Exception as error:
        print(f"helper error: {error}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    raise SystemExit(main(sys.argv))
