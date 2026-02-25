# CLAUDE.md

## Project

Trams is a terminal user interface for Microsoft Teams, built with Rust (ratatui + crossterm for TUI, reqwest for Graph API).

## Workspace Structure

- `trams-api/` — Microsoft Graph API client, auth, webhooks, models
- `trams-tui/` — Terminal UI application

## Rules

- Always run `cargo fmt --all`, `cargo clippy`, and `cargo test` before committing and fix any warnings/failures.

## Visual Verification

Use the capture + render harness to verify TUI rendering without running the full app:

```bash
# Capture live data (requires prior authentication)
cargo run --bin trams -- --capture fixture.json

# Capture and anonymize data for safe sharing
cargo run --bin trams -- --capture fixture.json --anonymize

# Render captured data to terminal text
cargo run --example render -- fixture.json

# Render with custom dimensions or a specific conversation
cargo run --example render -- fixture.json --width 160 --height 50 --conversation 2

# List available conversations in a fixture
cargo run --example render -- fixture.json --list
```

Integration tests in `trams-tui/tests/render_test.rs` use synthetic fixtures with `TestBackend` to verify rendering without captured data.
