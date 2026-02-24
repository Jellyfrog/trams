# CLAUDE.md

## Project

Lag is a terminal user interface for Microsoft Teams, built with Rust (ratatui + crossterm for TUI, reqwest for Graph API).

## Workspace Structure

- `lag-api/` — Microsoft Graph API client, auth, webhooks, models
- `lag-tui/` — Terminal UI application

## Rules

- Always run `cargo clippy` before committing and fix any warnings.
