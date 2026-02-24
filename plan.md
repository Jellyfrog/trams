# Trams - Microsoft Teams TUI in Rust

> **trams** (Swedish) = nonsense

A terminal user interface for Microsoft Teams, inspired by [Matterhorn](https://github.com/matterhorn-chat/matterhorn). Messaging only. Uses the official Microsoft Graph API (free tier). Supports business accounts (Microsoft Entra ID / Azure AD).

## Architecture

```
trams/
├── Cargo.toml              # Workspace root
├── trams-api/                 # Library crate: MS Graph API client
│   ├── Cargo.toml
│   └── src/
│       ├── lib.rs
│       ├── auth.rs          # Device code flow + token management
│       ├── client.rs        # HTTP client wrapper for Graph API
│       ├── models.rs        # Data types (Team, Channel, Chat, Message, User)
│       ├── teams.rs         # Teams & channels endpoints
│       ├── chats.rs         # 1:1 and group chat endpoints
│       ├── messages.rs      # Message listing & sending
│       ├── subscriptions.rs # Webhook subscription management
│       ├── webhook.rs       # Local HTTP server for receiving notifications
│       ├── tunnel.rs        # trycloudflare tunnel management
│       └── error.rs         # Error types
├── trams-tui/                 # Binary crate: Terminal UI
│   ├── Cargo.toml
│   └── src/
│       ├── main.rs          # Entry point, app lifecycle
│       ├── app.rs           # Application state & event loop
│       ├── ui/
│       │   ├── mod.rs
│       │   ├── layout.rs    # Matterhorn-style 3-panel layout
│       │   ├── sidebar.rs   # Teams/channels/chats list
│       │   ├── messages.rs  # Message display area
│       │   ├── input.rs     # Message composition
│       │   └── statusbar.rs # Status bar (connection, user info)
│       ├── event.rs         # Terminal + async event handling
│       ├── keybindings.rs   # Keyboard shortcuts
│       └── config.rs        # User configuration
├── Dockerfile
├── .github/workflows/ci.yml
└── plan.md
```

## Microsoft Graph API (Free Tier Only)

### Authentication
- **Device code flow** (`/oauth2/v2.0/devicecode`) for CLI-friendly login — zero config
- Microsoft Entra ID (Azure AD) for business/school accounts
- Uses `/organizations` authority (works for any Azure AD tenant, no tenant ID needed)
- Ships a default multi-tenant `client_id` — users just run `trams` and log in
- Optional: users can override `client_id` in `~/.config/trams/config.toml`
- Token refresh with MSAL-style token cache on disk

### Required Scopes (Delegated, Free)
- `User.Read` - read user profile
- `Team.ReadBasic.All` - list joined teams
- `Channel.ReadBasic.All` - list channels in teams
- `ChannelMessage.Read.All` - read channel messages
- `ChannelMessage.Send` - send channel messages
- `Chat.ReadWrite` - read/write 1:1 and group chats
- `ChatMessage.Read` - read chat messages
- `ChatMessage.Send` - send chat messages

### Free API Endpoints Used
| Endpoint | Description |
|----------|-------------|
| `GET /me` | Current user profile |
| `GET /me/joinedTeams` | List teams user belongs to |
| `GET /teams/{id}/channels` | List channels in a team |
| `GET /teams/{id}/channels/{id}/messages` | List messages in a channel |
| `GET /teams/{id}/channels/{id}/messages/{id}/replies` | List replies to a message |
| `POST /teams/{id}/channels/{id}/messages` | Send message to a channel |
| `GET /me/chats` | List 1:1 and group chats |
| `GET /chats/{id}/messages` | List messages in a chat |
| `POST /chats/{id}/messages` | Send message to a chat |
| `GET /chats/{id}/members` | List chat members |
| `POST /subscriptions` | Create change notification subscription |
| `PATCH /subscriptions/{id}` | Renew subscription |
| `DELETE /subscriptions/{id}` | Delete subscription |

### Metered APIs We Avoid
- `/chats/getAllMessages` - export all chats (metered, model A/B)
- `/teams/getAllMessages` - export all teams messages (metered, model A/B)
- Change notifications on `getAllMessages` resources (metered)

### Webhook Subscriptions (Free)
- Subscribe to **specific** channels: `/teams/{team-id}/channels/{channel-id}/messages`
- Subscribe to **specific** chats: `/chats/{chat-id}/messages`
- These per-resource subscriptions are free (not metered)
- Max subscription lifetime: ~60 minutes for chat/channel messages, auto-renew in background
- Notification payload includes `resourceData` with message delta

### trycloudflare Tunnel
- Spawn `cloudflared tunnel --url http://localhost:{port}` as a child process
- Parse the generated `*.trycloudflare.com` URL from stdout
- Use as `notificationUrl` when creating subscriptions
- No account, no config, free HTTPS endpoint
- Automatically restart tunnel if it drops

## TUI Design (Matterhorn-Inspired)

```
┌─────────────────────────────────────────────────────────┐
│ Trams - user@contoso.com                    ● Connected   │
├──────────────┬──────────────────────────────────────────┤
│ TEAMS        │ #general                                 │
│              │──────────────────────────────────────────│
│ ▸ Engineering│ [10:30] alice@contoso.com                │
│   #general   │ Hey everyone, the deploy went through    │
│   #random    │                                          │
│   #deploys   │ [10:32] bob@contoso.com                  │
│              │ Great! Any issues?                        │
│ ▸ Marketing  │                                          │
│   #campaigns │ [10:33] alice@contoso.com                │
│              │ None so far, all green ✓                  │
│ CHATS        │                                          │
│              │                                          │
│  Bob Smith   │                                          │
│  Carol, Dave │                                          │
│              │                                          │
│              │                                          │
│              │                                          │
├──────────────┼──────────────────────────────────────────┤
│              │ > type a message...                      │
└──────────────┴──────────────────────────────────────────┘
```

### Layout Panels
1. **Header bar** - App name, user identity, connection status
2. **Sidebar** (left) - Teams with collapsible channels + direct chats
3. **Message area** (right) - Messages with timestamps and sender
4. **Input bar** (bottom) - Message composition with multi-line support
5. **Status bar** - Errors, typing indicators, notifications

### Key Bindings (Matterhorn-Inspired)
| Key | Action |
|-----|--------|
| `Ctrl-q` | Quit |
| `Ctrl-n` / `Ctrl-p` | Next / previous channel |
| `Ctrl-g` | Quick channel switcher (fuzzy search) |
| `j` / `k` | Scroll messages (in select mode) |
| `Ctrl-s` | Enter message select mode |
| `Esc` | Exit current mode / cancel |
| `Enter` | Send message |
| `Alt-e` | Toggle multi-line editor |
| `Alt-a` | Jump to next unread |
| `Tab` | Switch focus between sidebar and messages |
| `r` | Reply to selected message (in select mode) |

## Crate Dependencies

### trams-api
- `reqwest` - HTTP client
- `serde` / `serde_json` - JSON serialization
- `tokio` - async runtime
- `axum` - lightweight HTTP server for webhook receiver
- `chrono` - datetime handling
- `thiserror` - error types
- `tracing` - structured logging
- `dirs` - XDG config/cache directories for token storage
- `url` - URL parsing

### trams-tui
- `ratatui` - TUI framework (successor to tui-rs)
- `crossterm` - terminal backend
- `tokio` - async runtime (shared with API)
- `tracing` / `tracing-subscriber` - logging
- `clap` - CLI argument parsing
- `toml` - config file parsing

## Docker Image (Distroless)

Multi-stage build:
1. **Builder stage**: `rust:latest` - compile with `--release`
2. **Runtime stage**: `gcr.io/distroless/cc-debian12` - minimal image with just the binary + CA certs

The Docker image runs `trams-tui` but could also be used to run just the API server component.

## GitHub Actions

### CI Workflow (`.github/workflows/ci.yml`)
- Triggers: push to `main`, pull requests
- Matrix: `ubuntu-latest`, `macos-latest`, `windows-latest`
- Steps: check, clippy, test, build release
- Cache: cargo registry + target directory
- Artifacts: release binaries for all platforms

### Docker Workflow
- Build and push Docker image on tags/releases
- Multi-arch: `linux/amd64`, `linux/arm64`

---

## Implementation Checklist

### Phase 1: Project Scaffolding
- [x] Initialize Cargo workspace with `trams-api` and `trams-tui` crates
- [x] Set up workspace `Cargo.toml` with shared dependencies
- [x] Add `trams-api/Cargo.toml` with dependencies
- [x] Add `trams-tui/Cargo.toml` with dependencies
- [x] Create stub `lib.rs` for trams-api and `main.rs` for trams-tui
- [x] Verify workspace builds cleanly

### Phase 2: trams-api - Error Types & Models
- [x] Define error types in `trams-api/src/error.rs`
- [x] Define data models: `Team`, `Channel`, `Chat`, `Message`, `User`, `Subscription` in `trams-api/src/models.rs`
- [x] Add serde deserialization for all Graph API response shapes
- [x] Add `GraphResponse<T>` wrapper for paginated responses (`@odata.nextLink`)

### Phase 3: trams-api - Authentication
- [x] Implement device code flow in `trams-api/src/auth.rs`
- [x] Token storage on disk (XDG cache dir)
- [x] Automatic token refresh on expiry
- [x] Multi-tenant support (`/common/oauth2/v2.0/` endpoints)
- [x] Configurable client_id (users register their own Azure AD app)

### Phase 4: trams-api - HTTP Client
- [x] Build Graph API client wrapper in `trams-api/src/client.rs`
- [x] Automatic `Authorization: Bearer` header injection
- [x] Retry on 429 (throttle) with `Retry-After` header respect
- [x] Pagination helper (follow `@odata.nextLink`)

### Phase 5: trams-api - Teams & Channels
- [x] `GET /me` - fetch current user profile in `trams-api/src/teams.rs`
- [x] `GET /me/joinedTeams` - list teams
- [x] `GET /teams/{id}/channels` - list channels

### Phase 6: trams-api - Chats
- [x] `GET /me/chats` - list 1:1 and group chats in `trams-api/src/chats.rs`
- [x] `GET /chats/{id}/members` - list chat members
- [x] Distinguish chat types (oneOnOne, group)

### Phase 7: trams-api - Messages
- [x] `GET /teams/{id}/channels/{id}/messages` - list channel messages in `trams-api/src/messages.rs`
- [x] `GET /teams/{id}/channels/{id}/messages/{id}/replies` - list replies
- [x] `POST /teams/{id}/channels/{id}/messages` - send channel message
- [x] `GET /chats/{id}/messages` - list chat messages
- [x] `POST /chats/{id}/messages` - send chat message
- [x] Handle message content types (text, html)

### Phase 8: trams-api - Webhook Subscriptions
- [x] Implement subscription CRUD in `trams-api/src/subscriptions.rs`
- [x] `POST /subscriptions` - create subscription for channel/chat messages
- [x] `PATCH /subscriptions/{id}` - renew before expiry
- [x] `DELETE /subscriptions/{id}` - cleanup on exit
- [x] Background task for auto-renewal

### Phase 9: trams-api - Webhook Receiver
- [x] HTTP server with axum in `trams-api/src/webhook.rs`
- [x] Handle subscription validation (respond to `validationToken` query param)
- [x] Parse incoming change notifications
- [x] Emit events via `tokio::sync::broadcast` channel
- [x] Lifecycle token validation

### Phase 10: trams-api - Cloudflare Tunnel
- [x] Spawn `cloudflared tunnel --url http://localhost:{port}` in `trams-api/src/tunnel.rs`
- [x] Parse tunnel URL from cloudflared stdout/stderr
- [x] Monitor child process, restart on failure
- [x] Graceful shutdown (kill child process on exit)

### Phase 11: trams-tui - Basic App Shell
- [x] Set up ratatui + crossterm in `trams-tui/src/main.rs`
- [x] Terminal initialization and cleanup (raw mode, alternate screen)
- [x] Basic event loop in `trams-tui/src/app.rs`
- [x] Async integration: bridge tokio tasks with terminal events in `trams-tui/src/event.rs`

### Phase 12: trams-tui - Layout
- [x] Implement 3-panel Matterhorn layout in `trams-tui/src/ui/layout.rs`
- [x] Header bar with user info and connection status
- [x] Sidebar panel with team/channel/chat tree
- [x] Message display area
- [x] Input bar at bottom
- [x] Status bar for errors/notifications

### Phase 13: trams-tui - Sidebar
- [x] Render teams with collapsible channel lists in `trams-tui/src/ui/sidebar.rs`
- [x] Render direct chats section
- [x] Highlight current selection
- [ ] Unread indicators
- [x] Keyboard navigation (up/down, enter to select, collapse/expand)

### Phase 14: trams-tui - Message Display
- [x] Render messages with timestamp and sender in `trams-tui/src/ui/messages.rs`
- [x] Scroll through message history
- [ ] Visual distinction for own messages
- [ ] Reply threading (indented replies)
- [x] Auto-scroll to latest message on new messages

### Phase 15: trams-tui - Input & Sending
- [x] Text input widget in `trams-tui/src/ui/input.rs`
- [x] Send on Enter
- [x] Multi-line toggle with Alt-e
- [ ] Input history (up/down arrow for previous messages)

### Phase 16: trams-tui - Keybindings & Navigation
- [x] Implement all keybindings in `trams-tui/src/keybindings.rs`
- [ ] Channel switcher (Ctrl-g fuzzy search)
- [x] Quick navigation (Ctrl-n/Ctrl-p, Alt-a for unread)
- [x] Message select mode (Ctrl-s)

### Phase 17: trams-tui - Integration
- [x] Wire up trams-api to trams-tui app state
- [x] Login flow on startup (device code displayed in TUI)
- [x] Load teams/channels/chats on auth success
- [x] Subscribe to active channel/chat webhooks
- [x] Real-time message updates from webhook events
- [x] Send messages through trams-api

### Phase 18: Configuration
- [x] Config file parsing (`~/.config/trams/config.toml`) in `trams-tui/src/config.rs`
- [ ] Configurable theme, keybindings
- [x] CLI args with clap (config path, log level, etc.)

### Phase 19: GitHub Actions CI
- [x] Create `.github/workflows/ci.yml`
- [x] Cargo check, clippy, test on matrix (ubuntu, macos, windows)
- [x] Cargo build --release
- [x] Upload release artifacts
- [x] Cargo cache for faster builds

### Phase 20: Docker
- [x] Create `Dockerfile` with multi-stage build
- [x] Builder: `rust:latest` with cargo build --release
- [x] Runtime: `gcr.io/distroless/cc-debian12`
- [x] Copy binary + CA certs
- [x] Add Docker build to CI workflow

### Phase 21: VHS Demo
- [x] Create `demo.tape` for VHS screenshot generation
