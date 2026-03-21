# amsdash

A dark, multi-pane terminal dashboard for macOS with live markets, news, football, cricket, space, UK economy, and Formula 1 data.

Built in Rust with `ratatui` and `crossterm`, with a Python helper for live data collection.

## Highlights

- Multi-pane terminal UI with keyboard-first navigation
- Live market charts for `Meta`, `VWRP`, and `HSBC FTSE ALL WORLD`
- BBC headlines with drill-down article detail and browser launch
- Football tables and scores for:
  - Premier League
  - Championship
  - League One
  - League Two
  - Scottish Premiership
- Football team drill-down with full current-season fixtures and results
- England cricket status
- Formula 1 summary and detail views
- UK economy pane with inflation, ISA rates, mortgage deals, and business headlines
- Space pane with ISS telemetry, world map detail view, and space news

## Screens And Views

The dashboard includes:

- `Markets`
- `BBC Headlines`
- `Space Desk`
- `Football Table`
- `Football Scores`
- `England Cricket`
- `UK Economy`
- `Formula 1`

Detail overlays are available for:

- news stories
- football teams
- space / ISS map
- economy rows
- Formula 1

## Tech Stack

- Rust
- `ratatui`
- `crossterm`
- Python 3

## Running

Requirements:

- macOS
- Rust toolchain
- Python 3

Start the app with:

```bash
cargo run
```

## Main Controls

- `Tab`, `h`, `l`: move between panes
- `j`, `k`: move within lists
- `[` and `]`: change market range or football league, depending on focus
- `Enter`: open detail view
- `b` or `Esc`: go back
- `r`: refresh all feeds
- `q`: quit

## Screenshots And Demo

GitHub will display images and animated GIFs directly in the README, so the simplest setup is:

1. Create a folder such as `docs/media/`
2. Add screenshots and an optional animated GIF there
3. Reference them from this README with standard Markdown

Example:

```md
## Screenshots

![Main dashboard](docs/media/dashboard-main.png)
![ISS detail view](docs/media/space-iss-detail.png)

## Demo

![Animated demo](docs/media/amsdash-demo.gif)
```

Recommended filenames:

- `docs/media/dashboard-main.png`
- `docs/media/football-team-detail.png`
- `docs/media/space-iss-detail.png`
- `docs/media/economy-detail.png`
- `docs/media/amsdash-demo.gif`

Ready-to-uncomment placeholder block:

```md
## Screenshots

![Main dashboard](docs/media/dashboard-main.png)
![Football team detail](docs/media/football-team-detail.png)
![ISS detail view](docs/media/space-iss-detail.png)
![Economy detail](docs/media/economy-detail.png)
![F1 detail](docs/media/f1-detail.png)

## Demo

![Animated demo](docs/media/amsdash-demo.gif)
```

## Data Notes

- Market ranges are cached for fast switching.
- Football leagues are prefetched for fast switching.
- Team detail is prefetched from the active league after football refresh completes.
- Most dashboard feeds refresh hourly.
- The ISS detail view refreshes every 5 seconds while open.

## Project Layout

- [src/main.rs](/Users/andy/code/amsdash/src/main.rs): app state, event loop, worker orchestration, rendering
- [src/data_sources.rs](/Users/andy/code/amsdash/src/data_sources.rs): Rust-side parsing and typed fetch helpers
- [scripts/fetch_data.py](/Users/andy/code/amsdash/scripts/fetch_data.py): live feed collection and scraping
- [AGENTS.md](/Users/andy/code/amsdash/AGENTS.md): deeper architecture/context for AI-assisted development

## Verification

Useful local checks:

```bash
cargo fmt
cargo check --offline
python3 -m py_compile scripts/fetch_data.py
```

## Current Caveats

- Public feeds can occasionally lag or change format.
- The ISS orbit path is based on sampled live positions and is good, but the terminal world-map projection still has some visual limitations at the wrap boundary.
- There is not yet a formal automated test suite.

## Status

This project is currently optimized for an immersive terminal dashboard experience rather than a library-style API surface. The UI and data sources are actively adaptable, and the codebase is structured to make new panes and feeds straightforward to add.
