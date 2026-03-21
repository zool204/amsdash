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
- news article detail
- space detail / ISS world map
- economy detail
- Formula 1 detail

## Core Files

- [src/main.rs](/Users/andy/code/amsdash/src/main.rs)
  The app runtime, event loop, async worker orchestration, view state, keyboard handling, and all rendering.

- [src/data_sources.rs](/Users/andy/code/amsdash/src/data_sources.rs)
  Parsing and Rust-side fetch helpers. This is the boundary between the Rust UI and the Python data helper.

- [scripts/fetch_data.py](/Users/andy/code/amsdash/scripts/fetch_data.py)
  All live feed collection and scraping logic. Rust shells out to this script for external data.

- [Cargo.toml](/Users/andy/code/amsdash/Cargo.toml)
  Minimal Rust dependencies.

## Architecture Overview

The app is intentionally split into:

1. `Python helper`
   Fetches and normalizes live data from public feeds/APIs.

2. `Rust parser layer`
   Converts helper stdout into typed Rust structs.

3. `Rust TUI`
   Owns state, async workers, caching, selection logic, refresh timing, and rendering.

This split keeps brittle scraping logic out of the TUI code.

## Runtime Model

### Main Loop

The entrypoint and app loop live in [src/main.rs](/Users/andy/code/amsdash/src/main.rs).

Important runtime constants:

- `REFRESH_INTERVAL = 3600s`
- `ISS_DETAIL_REFRESH_INTERVAL = 5s`
- `TICK_RATE = 120ms`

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

Each pane updates independently as its own worker finishes.

This is important: do not collapse this back into a monolithic blocking refresh unless there is a very strong reason.

### ISS Detail Refresh

The space detail overlay uses a separate high-frequency telemetry refresh:

- normal dashboard space feed: hourly with other feeds
- ISS detail telemetry/orbit refresh: every 5 seconds while the overlay is open

This behavior is separate on purpose so the map can move in near real time without refreshing the whole app.

## State And Views

Key enums in [src/main.rs](/Users/andy/code/amsdash/src/main.rs):

- `Pane`
  Main dashboard focus targets.

- `View`
  `Dashboard`, `TeamDetail`, `NewsDetail`, `SpaceDetail`, `EconomyDetail`, `F1Detail`

- `WorkerMessage`
  Messages sent back from background threads.

`App` is the primary runtime state container.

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
- `team <slug> <team_name>`
- `news <url>`
- `iss`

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
- `F1ROUND|...`
- `F1DRIVER|...`
- `F1TEAM|...`
- `F1RESULT|...`
- `F1NEXT|...`

`src/data_sources.rs` parses those lines into typed structs.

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
- scrolls only when selection reaches the visible boundary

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

## Data Sources

The project uses public feeds/APIs and light scraping. Expect these to be somewhat brittle.

Examples include:

- Yahoo Finance for markets
- BBC RSS for headlines/business
- Football Web Pages for league tables, fixtures, and team detail
- `wheretheiss.at` for ISS telemetry/positions
- Spaceflight News for space headlines
- ONS / money comparison sites for economy data
- Jolpica / Ergast-compatible API for F1

When changing a feed:

- prefer preserving the current output record format unless the Rust parser is updated in the same change
- keep failures graceful
- preserve "loading" or fallback behavior in the UI

## Keyboard Model

Main dashboard behavior:

- `Tab`, `h`, `l` move between panes
- `j`, `k` move selections within focused panes
- `[` and `]` switch market range or football league depending on focus
- `Enter` opens detail
- `r` refreshes all feeds
- `q` quits

Overlay behavior:

- `b` / `Esc` returns to dashboard
- news detail: `Enter` opens source in browser
- space detail: `j` / `k` select space headlines, `Enter` opens article detail
- economy detail: `Enter` opens source page or article detail depending on row type

## Safe Change Guidance

If you are changing behavior in this repo:

- prefer keeping the Python helper responsible for network/data-format work
- prefer keeping Rust focused on app state and rendering
- avoid blocking the UI on a single slow feed
- preserve cached league and market switching behavior
- preserve near-real-time ISS detail refresh

If you need to introduce a new feed, the usual pattern is:

1. add a new helper command or extend an existing one in [scripts/fetch_data.py](/Users/andy/code/amsdash/scripts/fetch_data.py)
2. add parse support in [src/data_sources.rs](/Users/andy/code/amsdash/src/data_sources.rs)
3. add worker messages, refresh logic, and rendering in [src/main.rs](/Users/andy/code/amsdash/src/main.rs)

## Verification

There are no formal tests right now. The normal verification loop is:

```bash
cargo fmt
cargo check --offline
python3 -m py_compile scripts/fetch_data.py
```

For live helper smoke tests, use targeted commands like:

```bash
python3 scripts/fetch_data.py markets
python3 scripts/fetch_data.py football
python3 scripts/fetch_data.py iss
python3 scripts/fetch_data.py team coventry-city "Coventry City"
```

## Good First Places To Look

If you are trying to understand behavior quickly:

- app refresh orchestration:
  [src/main.rs](/Users/andy/code/amsdash/src/main.rs)

- rendering and pane layout:
  [src/main.rs](/Users/andy/code/amsdash/src/main.rs)

- typed fetch/parsing boundary:
  [src/data_sources.rs](/Users/andy/code/amsdash/src/data_sources.rs)

- live feed logic:
  [scripts/fetch_data.py](/Users/andy/code/amsdash/scripts/fetch_data.py)

## Current Known Rough Edges

- ISS orbit wrap still has some visual limitations in the TUI projection.
- Public data feeds may occasionally lag or change HTML/API shape.
- There is no test suite yet.
- The helper output format is tightly coupled to Rust parsing, so keep those changes synchronized.
