# Lag - Microsoft Teams TUI in Rust

> **lag** (Swedish) = team / teams

A terminal user interface for Microsoft Teams, inspired by [Matterhorn](https://github.com/matterhorn-chat/matterhorn). Messaging only. Uses the official Microsoft Graph API (free tier). Supports business accounts (Microsoft Entra ID / Azure AD).

## Architecture

```
lag/
├── Cargo.toml              # Workspace root
├── lag-api/                 # Library crate: MS Graph API client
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
├── lag-tui/                 # Binary crate: Terminal UI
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
- **Device code flow** (`/oauth2/v2.0/devicecode`) for CLI-friendly login
- Microsoft Entra ID (Azure AD) for business accounts
- Multi-tenant app registration (`common` authority)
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
│ Lag - user@contoso.com                    ● Connected   │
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

### lag-api
- `reqwest` - HTTP client
- `serde` / `serde_json` - JSON serialization
- `tokio` - async runtime
- `axum` - lightweight HTTP server for webhook receiver
- `chrono` - datetime handling
- `thiserror` - error types
- `tracing` - structured logging
- `dirs` - XDG config/cache directories for token storage
- `url` - URL parsing

### lag-tui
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

The Docker image runs `lag-tui` but could also be used to run just the API server component.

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
- [ ] Initialize Cargo workspace with `lag-api` and `lag-tui` crates
- [ ] Set up workspace `Cargo.toml` with shared dependencies
- [ ] Add `lag-api/Cargo.toml` with dependencies
- [ ] Add `lag-tui/Cargo.toml` with dependencies
- [ ] Create stub `lib.rs` for lag-api and `main.rs` for lag-tui
- [ ] Verify workspace builds cleanly

### Phase 2: lag-api - Error Types & Models
- [ ] Define error types in `lag-api/src/error.rs`
- [ ] Define data models: `Team`, `Channel`, `Chat`, `Message`, `User`, `Subscription` in `lag-api/src/models.rs`
- [ ] Add serde deserialization for all Graph API response shapes
- [ ] Add `GraphResponse<T>` wrapper for paginated responses (`@odata.nextLink`)

### Phase 3: lag-api - Authentication
- [ ] Implement device code flow in `lag-api/src/auth.rs`
- [ ] Token storage on disk (XDG cache dir)
- [ ] Automatic token refresh on expiry
- [ ] Multi-tenant support (`/common/oauth2/v2.0/` endpoints)
- [ ] Configurable client_id (users register their own Azure AD app)

### Phase 4: lag-api - HTTP Client
- [ ] Build Graph API client wrapper in `lag-api/src/client.rs`
- [ ] Automatic `Authorization: Bearer` header injection
- [ ] Retry on 429 (throttle) with `Retry-After` header respect
- [ ] Pagination helper (follow `@odata.nextLink`)

### Phase 5: lag-api - Teams & Channels
- [ ] `GET /me` - fetch current user profile in `lag-api/src/teams.rs`
- [ ] `GET /me/joinedTeams` - list teams
- [ ] `GET /teams/{id}/channels` - list channels

### Phase 6: lag-api - Chats
- [ ] `GET /me/chats` - list 1:1 and group chats in `lag-api/src/chats.rs`
- [ ] `GET /chats/{id}/members` - list chat members
- [ ] Distinguish chat types (oneOnOne, group)

### Phase 7: lag-api - Messages
- [ ] `GET /teams/{id}/channels/{id}/messages` - list channel messages in `lag-api/src/messages.rs`
- [ ] `GET /teams/{id}/channels/{id}/messages/{id}/replies` - list replies
- [ ] `POST /teams/{id}/channels/{id}/messages` - send channel message
- [ ] `GET /chats/{id}/messages` - list chat messages
- [ ] `POST /chats/{id}/messages` - send chat message
- [ ] Handle message content types (text, html)

### Phase 8: lag-api - Webhook Subscriptions
- [ ] Implement subscription CRUD in `lag-api/src/subscriptions.rs`
- [ ] `POST /subscriptions` - create subscription for channel/chat messages
- [ ] `PATCH /subscriptions/{id}` - renew before expiry
- [ ] `DELETE /subscriptions/{id}` - cleanup on exit
- [ ] Background task for auto-renewal

### Phase 9: lag-api - Webhook Receiver
- [ ] HTTP server with axum in `lag-api/src/webhook.rs`
- [ ] Handle subscription validation (respond to `validationToken` query param)
- [ ] Parse incoming change notifications
- [ ] Emit events via `tokio::sync::broadcast` channel
- [ ] Lifecycle token validation

### Phase 10: lag-api - Cloudflare Tunnel
- [ ] Spawn `cloudflared tunnel --url http://localhost:{port}` in `lag-api/src/tunnel.rs`
- [ ] Parse tunnel URL from cloudflared stdout/stderr
- [ ] Monitor child process, restart on failure
- [ ] Graceful shutdown (kill child process on exit)

### Phase 11: lag-tui - Basic App Shell
- [ ] Set up ratatui + crossterm in `lag-tui/src/main.rs`
- [ ] Terminal initialization and cleanup (raw mode, alternate screen)
- [ ] Basic event loop in `lag-tui/src/app.rs`
- [ ] Async integration: bridge tokio tasks with terminal events in `lag-tui/src/event.rs`

### Phase 12: lag-tui - Layout
- [ ] Implement 3-panel Matterhorn layout in `lag-tui/src/ui/layout.rs`
- [ ] Header bar with user info and connection status
- [ ] Sidebar panel with team/channel/chat tree
- [ ] Message display area
- [ ] Input bar at bottom
- [ ] Status bar for errors/notifications

### Phase 13: lag-tui - Sidebar
- [ ] Render teams with collapsible channel lists in `lag-tui/src/ui/sidebar.rs`
- [ ] Render direct chats section
- [ ] Highlight current selection
- [ ] Unread indicators
- [ ] Keyboard navigation (up/down, enter to select, collapse/expand)

### Phase 14: lag-tui - Message Display
- [ ] Render messages with timestamp and sender in `lag-tui/src/ui/messages.rs`
- [ ] Scroll through message history
- [ ] Visual distinction for own messages
- [ ] Reply threading (indented replies)
- [ ] Auto-scroll to latest message on new messages

### Phase 15: lag-tui - Input & Sending
- [ ] Text input widget in `lag-tui/src/ui/input.rs`
- [ ] Send on Enter
- [ ] Multi-line toggle with Alt-e
- [ ] Input history (up/down arrow for previous messages)

### Phase 16: lag-tui - Keybindings & Navigation
- [ ] Implement all keybindings in `lag-tui/src/keybindings.rs`
- [ ] Channel switcher (Ctrl-g fuzzy search)
- [ ] Quick navigation (Ctrl-n/Ctrl-p, Alt-a for unread)
- [ ] Message select mode (Ctrl-s)

### Phase 17: lag-tui - Integration
- [ ] Wire up lag-api to lag-tui app state
- [ ] Login flow on startup (device code displayed in TUI)
- [ ] Load teams/channels/chats on auth success
- [ ] Subscribe to active channel/chat webhooks
- [ ] Real-time message updates from webhook events
- [ ] Send messages through lag-api

### Phase 18: Configuration
- [ ] Config file parsing (`~/.config/lag/config.toml`) in `lag-tui/src/config.rs`
- [ ] Configurable client_id, theme, keybindings
- [ ] CLI args with clap (config path, log level, etc.)

### Phase 19: GitHub Actions CI
- [ ] Create `.github/workflows/ci.yml`
- [ ] Cargo check, clippy, test on matrix (ubuntu, macos, windows)
- [ ] Cargo build --release
- [ ] Upload release artifacts
- [ ] Cargo cache for faster builds

### Phase 20: Docker
- [ ] Create `Dockerfile` with multi-stage build
- [ ] Builder: `rust:latest` with cargo build --release
- [ ] Runtime: `gcr.io/distroless/cc-debian12`
- [ ] Copy binary + CA certs
- [ ] Add Docker build to CI workflow
