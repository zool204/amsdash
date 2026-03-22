# AGENTS.md

This file is a high-signal orientation guide for AI assistants working on `amsdash`.

## What This Project Is

`amsdash` is a Rust terminal dashboard for macOS built with `ratatui` + `crossterm`.

It presents a dark multi-pane "geeky control room" UI with:

- Markets
- BBC news
- Space / ISS telemetry
- Football league table and scores
- England cricket
- UK economy
- Formula 1

It also supports drill-down overlays for:

- football team season results/fixtures
- football match detail
- news article detail
- space detail / ISS world map
- economy detail
- Formula 1 board detail
- Formula 1 race detail
- Formula 1 driver / constructor season detail

## Core Files

- [src/main.rs](/Users/andy/code/amsdash/src/main.rs)
  The app runtime, event loop, async worker orchestration, view state, keyboard handling, and top-level rendering orchestration.

- [src/lib.rs](/Users/andy/code/amsdash/src/lib.rs)
  The library crate entry point exposing the shared modules used by the binary and integration tests.

- [src/data_sources.rs](/Users/andy/code/amsdash/src/data_sources.rs)
  Thin public boundary for helper execution and parsed models.

- [src/data_sources_helper.rs](/Users/andy/code/amsdash/src/data_sources_helper.rs)
  Runs the Python helper and resolves the helper script path.

- [src/data_sources_models.rs](/Users/andy/code/amsdash/src/data_sources_models.rs)
  Typed Rust structs used across the app.

- [src/data_sources_parsers.rs](/Users/andy/code/amsdash/src/data_sources_parsers.rs)
  Parses line-oriented helper output into typed Rust structs.

- [src/detail_text.rs](/Users/andy/code/amsdash/src/detail_text.rs)
  Pure text-formatting helpers for match and F1 detail panes.

- [src/space_map.rs](/Users/andy/code/amsdash/src/space_map.rs)
  Pure ISS map/orbit helper logic.

- [src/ui_helpers.rs](/Users/andy/code/amsdash/src/ui_helpers.rs)
  Reusable layout/formatting helpers for the TUI.

- [scripts/fetch_data.py](/Users/andy/code/amsdash/scripts/fetch_data.py)
  All live feed collection and scraping logic. Rust shells out to this script for external data.

- [scripts/build_dmg.sh](/Users/andy/code/amsdash/scripts/build_dmg.sh)
  Builds the local macOS installer package and dmg.

- [scripts/reinstall_local.sh](/Users/andy/code/amsdash/scripts/reinstall_local.sh)
  One-step local rebuild + uninstall + reinstall flow.

- [scripts/uninstall_local.sh](/Users/andy/code/amsdash/scripts/uninstall_local.sh)
  Removes the local installed CLI and forgets the package receipt.

## Architecture Overview

The app is intentionally split into:

1. `Python helper`
   Fetches and normalizes live data from public feeds/APIs.

2. `Rust helper runner + parser layer`
   Runs the helper, parses its stdout, and converts it into typed Rust structs.

3. `Rust library helpers`
   Keeps pure formatting, layout, and orbit-math logic outside the app loop.

4. `Rust TUI`
   Owns state, async workers, caching, selection logic, refresh timing, and rendering.

This split keeps brittle scraping logic out of the TUI code and makes the pure logic testable.

## Runtime Model

### Main Loop

The entrypoint and app loop live in [src/main.rs](/Users/andy/code/amsdash/src/main.rs).

Important runtime constants:

- `REFRESH_INTERVAL = 3600s`
- `ISS_DETAIL_REFRESH_INTERVAL = 10s`
- `ISS_ORBIT_REFRESH_INTERVAL = 300s`
- `TICK_RATE = 120ms`
- `TEAM_PREFETCH_CONCURRENCY = 2`
- `TEAM_PREFETCH_REQUEST_SPACING = 1s`
- `MANUAL_REFRESH_COOLDOWN = 15s`

The dashboard refreshes feeds in parallel rather than with a single blocking refresh.

### Async Feed Refresh

`App::spawn_all_refreshes()` in [src/main.rs](/Users/andy/code/amsdash/src/main.rs) kicks off parallel workers for:

- markets
- headlines
- football
- cricket
- space
- economy
- F1
- ISS live telemetry
- ISS orbit path

Each pane updates independently as its own worker finishes.

This is important: do not collapse this back into a monolithic blocking refresh unless there is a very strong reason.

### ISS Detail Refresh

The space detail overlay uses a split refresh model:

- normal dashboard space feed: hourly with other feeds
- ISS live marker / telemetry: every 10 seconds while the overlay is open
- ISS orbital path snapshot: every 5 minutes while the overlay is open

This split is deliberate. The live marker needs to feel current, but the green path does not need to be regenerated every few seconds.

### Manual Refresh Cooldown

Manual `r` refreshes are intentionally throttled.

This is a rate-limit protection measure, not an accident. If you change it, think about upstream provider traffic, not just UI responsiveness.

## State And Views

Key enums in [src/main.rs](/Users/andy/code/amsdash/src/main.rs):

- `Pane`
  Main dashboard focus targets.

- `View`
  Base overlays:
  `Dashboard`, `TeamDetail`, `SpaceDetail`, `EconomyDetail`, `F1Detail`

- `ModalView`
  Stacked overlays rendered on top of the base view:
  `ArticleDetail`, `MatchDetail`, `F1RaceDetail`, `F1ParticipantDetail`

- `WorkerMessage`
  Messages sent back from background threads.

`App` is the primary runtime state container.

Important behavior:

- the app now uses a layered overlay model
- `Esc` / `b` should close the topmost focused layer first
- article detail and match / F1 detail panes should stack on top of the current base overlay instead of replacing it

## Data Flow

### Rust -> Python

Rust runs [scripts/fetch_data.py](/Users/andy/code/amsdash/scripts/fetch_data.py) with commands such as:

- `markets`
- `headlines`
- `football`
- `cricket`
- `space`
- `economy`
- `f1`
- `f1race <round>`
- `f1participant <driver|constructor> <id>`
- `team <slug> <team_name>`
- `match <path>`
- `news <url>`
- `iss`
- `isslive`
- `issorbit`

### Python -> Rust

The Python helper prints line-oriented records like:

- `STOCK|...`
- `HEADLINE|...`
- `TABLE|...`
- `MATCH|...`
- `CRICKET|...`
- `SPACEISS|...`
- `SPACEHEADLINE|...`
- `SPACEPOINT|...`
- `ECON|...`
- `ISAEASY|...`
- `ISAFIXED|...`
- `MORTGAGE|...`
- `BIZ|...`
- `TEAM|...`
- `GAME|...`
- `MINFO|...`
- `MSCORER|...`
- `MBOOK|...`
- `MSEND|...`
- `MNOTE|...`
- `MLINEUP|...`
- `MSUB|...`
- `F1ROUND|...`
- `F1DRIVER|...`
- `F1TEAM|...`
- `F1RESULT|...`
- `F1NEXT|...`
- `F1RACEINFO|...`
- `F1QUALI|...`
- `F1SPRINTQUALI|...`
- `F1SPRINT|...`
- `F1RACERESULT|...`
- `F1PINFO|...`
- `F1PDRIVER|...`
- `F1PCON|...`
- `ARTICLE|...`
- `PARA|...`

The helper output format is tightly coupled to Rust parsing. If you change a record, update the parser in the same change.

## Caching And Prefetching

### Markets

Markets are prefetched for all supported ranges:

- `1D`
- `1W`
- `1M`
- `3M`
- `6M`
- `1Y`
- `5Y`

Switching ranges in the UI should be local and instant.

### Football

Football fetches all configured leagues in one refresh:

- Premier League
- Championship
- League One
- League Two
- Scottish Premiership

League switching should be local and instant.

The default league is auto-detected from Coventry City's current league and then stored in app state.

### Team Detail

Football team drill-downs are prefetched from the active league after football refresh completes.

This means:

- opening a team should usually be instant
- changing league should trigger prefetch warming for that league
- team detail cache is tied to football refresh lifecycle

If football data is refreshed, team detail cache should be treated as stale and refreshed accordingly.

Important rate-limit lessons:

- team prefetching is intentionally throttled to low concurrency
- team prefetch launches are intentionally spaced out
- do not go back to spawning one request per club all at once

### F1

Jolpica responses are cached on disk in `/tmp/amsdash-cache` for 5 minutes.

This is an important protection against rate limiting and flaky upstream responses. Repeatedly opening F1 detail panes should usually reuse cached season data rather than hammer the API.

Also note:

- season-wide result endpoints need an explicit high `limit` to avoid silent truncation
- without that limit, some drivers/constructors appear to "lose" later race results

## Important Rendering Details

### Dashboard Loading States

All panes should show an explicit loading state when their data is not yet available.

This is now a design expectation, not an optional nicety.

If you add a pane or a new subpanel, give it:

- a textual loading label
- an animated loading bar
- a short explanation of what is arriving

### League Table

The football table has some deliberate presentation rules:

- position and club are left aligned
- numeric columns are right aligned
- a little right-side breathing room is preserved
- league switching order is fixed:
  - Premier League
  - Championship
  - League One
  - League Two
  - Scottish Premiership

### Team Detail View

The team detail overlay:

- shows full current-season schedule/results
- highlights cup/non-league matches
- highlights the most recent completed result on entry
- uses fixed left-aligned columns for date / club / competition / result-time
- keeps the table compact and left aligned instead of stretching full width
- scrolls only when selection reaches the visible boundary

Selecting a row opens a stacked match-detail modal.

### Match Detail View

The football match-detail modal:

- stacks on top of the team detail pane
- keeps home and away lineups side by side
- uses the lower area for scorers, bookings, dismissals, notes, and other events
- only shows manager lines if the source page actually exposes them

### Space / ISS Map

The ISS detail overlay is one of the trickiest parts of the app.

Current design:

- map renders immediately from summary telemetry
- orbital path may arrive slightly later
- red direction marker shows ISS direction of travel
- green path is derived from sampled ISS positions

Important caveat:

The green orbital path is still imperfect at the world-wrap boundary. The data itself is much better than before, but the terminal projection/canvas model still makes the wrap tricky. Several improvements have already been attempted:

- real sampled ISS positions instead of a fake sine wave
- denser sampling
- dateline-aware segment splitting
- mirrored wrap stubs

If you revisit this, assume the remaining issue is likely a rendering/projection limitation rather than bad ISS coordinates.

### F1 Detail Views

The Formula 1 feature now has multiple layers:

- a base F1 board overlay with drivers, constructors, and results panes
- a stacked race-weekend modal for completed races
- a stacked participant-season modal for a selected driver or constructor

Important presentation rules:

- F1 drivers and results lists are left aligned
- "Results so far" should show each completed race on one line with the top 3 finishers
- qualifying and race result are shown side by side
- sprint qualifying and sprint result are shown side by side when present
- fastest lap is called out and highlighted in the race result section

Source limitation:

- practice classification results are not available from the current Jolpica source in the needed way
- do not render empty practice panels; if there is no real classification data, omit the section

## Data Sources

The project uses public feeds/APIs and light scraping. Expect these to be somewhat brittle.

Examples include:

- Yahoo Finance for markets
- BBC RSS for headlines/business
- Football Web Pages for league tables, fixtures, team detail, and match detail
- `wheretheiss.at` for ISS telemetry/positions
- Spaceflight News for space headlines
- ONS / money comparison sites for economy data
- Jolpica / Ergast-compatible API for F1
- TheSportsDB for cricket detection

When changing a feed:

- prefer preserving the current output record format unless the Rust parser is updated in the same change
- keep failures graceful
- preserve "loading" or fallback behavior in the UI
- think about rate limits and retries, not just happy-path parsing

## Packaging And Local Install

The project has local macOS installer support.

Important packaging notes:

- the helper lookup is portable-friendly and checks installed locations before falling back to the source tree
- the installed CLI expects `python3` to exist at runtime
- `scripts/build_dmg.sh` produces timestamped installers plus stable `amsdash-latest.pkg` and `amsdash-latest.dmg` aliases
- `scripts/reinstall_local.sh` is the one-step local reinstall command

## Keyboard Model

Main dashboard behavior:

- `Tab`, `h`, `l` move between panes
- `j`, `k` move selections within focused panes
- `[` and `]` switch market range or football league depending on focus
- `Enter` opens detail
- `r` refreshes all feeds, subject to the manual refresh cooldown
- `q` quits

Overlay behavior:

- `b` / `Esc` closes the currently focused pane first
- article detail: `Enter` opens source in browser
- team detail: `Enter` opens match detail
- space detail: `j` / `k` select space headlines, `Enter` opens article detail
- economy detail: `Enter` opens source page or article detail depending on row type
- F1 detail: `h` / `l` switch sub-focus between drivers / constructors / results
- F1 detail: `Enter` opens participant detail from drivers/constructors or race detail from results

## Safe Change Guidance

If you are changing behavior in this repo:

- prefer keeping the Python helper responsible for network/data-format work
- prefer keeping Rust focused on app state and rendering
- keep pure formatting and orbit-math logic in the extracted Rust helper modules where possible
- avoid blocking the UI on a single slow feed
- preserve cached league and market switching behavior
- preserve the split ISS live/orbit refresh model
- preserve the manual refresh cooldown unless you have a strong reason
- preserve F1 caching and football prefetch throttling unless you deliberately redesign rate-limit handling

If you need to introduce a new feed, the usual pattern is:

1. add a new helper command or extend an existing one in [scripts/fetch_data.py](/Users/andy/code/amsdash/scripts/fetch_data.py)
2. add parse support in [src/data_sources_parsers.rs](/Users/andy/code/amsdash/src/data_sources_parsers.rs)
3. expose the fetch in [src/data_sources_helper.rs](/Users/andy/code/amsdash/src/data_sources_helper.rs) / [src/data_sources.rs](/Users/andy/code/amsdash/src/data_sources.rs)
4. add worker messages, refresh logic, and rendering in [src/main.rs](/Users/andy/code/amsdash/src/main.rs)

## Verification

There is now a real Rust test suite.

Normal verification loop:

```bash
cargo fmt
cargo check --offline
cargo test --offline
python3 -m py_compile scripts/fetch_data.py
```

Rust test conventions:

- unit tests live next to the code in `#[cfg(test)]` modules
- integration tests live under [tests/](/Users/andy/code/amsdash/tests)

Current test locations include:

- [src/data_sources_parsers.rs](/Users/andy/code/amsdash/src/data_sources_parsers.rs)
- [src/detail_text.rs](/Users/andy/code/amsdash/src/detail_text.rs)
- [src/space_map.rs](/Users/andy/code/amsdash/src/space_map.rs)
- [src/ui_helpers.rs](/Users/andy/code/amsdash/src/ui_helpers.rs)
- [tests/public_helpers.rs](/Users/andy/code/amsdash/tests/public_helpers.rs)

For live helper smoke tests, use targeted commands like:

```bash
python3 scripts/fetch_data.py markets
python3 scripts/fetch_data.py football
python3 scripts/fetch_data.py f1
python3 scripts/fetch_data.py f1race 2
python3 scripts/fetch_data.py f1participant driver norris
python3 scripts/fetch_data.py team coventry-city "Coventry City"
python3 scripts/fetch_data.py isslive
python3 scripts/fetch_data.py issorbit
```

## Good First Places To Look

If you are trying to understand behavior quickly:

- app refresh orchestration and event handling:
  [src/main.rs](/Users/andy/code/amsdash/src/main.rs)

- helper execution and typed fetch boundary:
  [src/data_sources_helper.rs](/Users/andy/code/amsdash/src/data_sources_helper.rs)
  [src/data_sources.rs](/Users/andy/code/amsdash/src/data_sources.rs)

- helper output parsers:
  [src/data_sources_parsers.rs](/Users/andy/code/amsdash/src/data_sources_parsers.rs)

- shared pure formatting helpers:
  [src/detail_text.rs](/Users/andy/code/amsdash/src/detail_text.rs)
  [src/ui_helpers.rs](/Users/andy/code/amsdash/src/ui_helpers.rs)

- ISS orbit helper logic:
  [src/space_map.rs](/Users/andy/code/amsdash/src/space_map.rs)

- live feed logic:
  [scripts/fetch_data.py](/Users/andy/code/amsdash/scripts/fetch_data.py)

## Current Known Rough Edges

- ISS orbit wrap still has some visual limitations in the TUI projection.
- Public data feeds may occasionally lag or change HTML/API shape.
- Practice-session classification data is not available in the needed form from the current F1 source.
- The helper output format is tightly coupled to Rust parsing, so keep those changes synchronized.
- Upstream rate limits are not fully documented, so keep polling/caching protections in mind when changing refresh behavior.
