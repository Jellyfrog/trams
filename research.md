# Trams - Codebase Analysis & Research Report

## 1. Project Overview

**Trams** (Swedish for "nonsense") is a terminal user interface (TUI) for Microsoft Teams, written in Rust. It is inspired by [Matterhorn](https://github.com/matterhorn-chat/matterhorn), a similar TUI for Mattermost. The project enables users to interact with Microsoft Teams entirely from the terminal -- browsing teams, channels, and chats; reading and sending messages; and receiving real-time notifications -- all through a vi-inspired keyboard-driven interface.

The project lives at `https://github.com/Jellyfrog/Trams` and is licensed under MIT.

---

## 2. Architecture

### 2.1 Workspace Structure

Trams is a Rust workspace consisting of two crates:

```
trams/
+-- Cargo.toml              # Workspace root (resolver v2)
+-- trams-api/                 # Library crate: MS Graph API client
|   +-- Cargo.toml
|   +-- src/ (10 modules)
|   +-- tests/ (2 test files)
+-- trams-tui/                 # Binary crate: Terminal UI
|   +-- Cargo.toml
|   +-- src/ (12 modules)
|   +-- tests/ (1 test file)
+-- assets/                  # SVG screenshot
+-- .github/workflows/       # CI configuration
+-- Dockerfile               # Multi-stage Docker build
+-- demo.tape                # VHS demo script
+-- plan.md                  # Original implementation plan
```

### 2.2 Crate Separation

The two-crate design enforces a clean separation of concerns:

- **`trams-api`** is a pure library crate with zero terminal dependencies. It handles all interaction with the Microsoft Graph API: authentication, HTTP requests, data models, webhook subscriptions, the webhook receiver server, and Cloudflare tunnel management. It could theoretically be used by any Rust application that needs to interact with Teams.

- **`trams-tui`** is the binary crate that depends on `trams-api`. It handles terminal rendering, user input, application state, configuration, and the main event loop. It imports `trams-api` as a local path dependency.

### 2.3 Code Statistics

| Area | Files | Lines of Code |
|------|-------|---------------|
| `trams-api/src/` | 10 | ~1,180 |
| `trams-api/tests/` | 2 | ~419 |
| `trams-tui/src/` | 12 | ~2,597 |
| `trams-tui/tests/` | 1 | ~34 |
| **Total Rust** | **25** | **~4,230** |

The project is compact -- under 4,300 lines of Rust total including tests.

---

## 3. Dependencies

### 3.1 Workspace-Level Dependencies

Shared across both crates via `[workspace.dependencies]`:

| Dependency | Version | Purpose |
|---|---|---|
| `tokio` | 1 (full) | Async runtime |
| `serde` | 1 (derive) | Serialization framework |
| `serde_json` | 1 | JSON parsing |
| `reqwest` | 0.12 (json, rustls-tls) | HTTP client |
| `chrono` | 0.4 (serde) | Date/time handling |
| `thiserror` | 2 | Error derive macros |
| `tracing` | 0.1 | Structured logging |
| `tracing-subscriber` | 0.3 (env-filter) | Log subscriber |
| `url` | 2 | URL parsing |

### 3.2 trams-api Specific Dependencies

| Dependency | Version | Purpose |
|---|---|---|
| `axum` | 0.8 | HTTP server for webhook receiver |
| `dirs` | 6 | XDG directory paths (config/cache) |

### 3.3 trams-tui Specific Dependencies

| Dependency | Version | Purpose |
|---|---|---|
| `ratatui` | 0.29 | TUI rendering framework |
| `crossterm` | 0.28 | Terminal backend (raw mode, events) |
| `clap` | 4 (derive) | CLI argument parsing |
| `toml` | 0.8 | Configuration file parsing |
| `anyhow` | 1 | Error handling in main |
| `dirs` | 6 | XDG directory paths |

Notable: `reqwest` uses `rustls-tls` with `default-features = false`, meaning it does **not** depend on OpenSSL -- it uses the pure-Rust TLS implementation instead. This simplifies cross-compilation and the Docker build.

---

## 4. The `trams-api` Crate (Library)

### 4.1 Module Map

```
trams-api/src/
+-- lib.rs              # Public re-exports
+-- error.rs            # Error types (TramsError enum)
+-- models.rs           # All data structures
+-- auth.rs             # OAuth2 device code flow
+-- client.rs           # HTTP client wrapper
+-- teams.rs            # Teams & channels API endpoints
+-- chats.rs            # Chat API endpoints
+-- messages.rs         # Message read/send API endpoints
+-- subscriptions.rs    # Webhook subscription lifecycle
+-- webhook.rs          # Local HTTP server for notifications
+-- tunnel.rs           # Cloudflare tunnel management
```

### 4.2 Error Handling (`error.rs`)

Uses `thiserror` to define a `TramsError` enum with variants:

- `Http` -- wraps `reqwest::Error`
- `Json` -- wraps `serde_json::Error`
- `Io` -- wraps `std::io::Error`
- `Auth(String)` -- authentication failures
- `TokenExpired` -- token refresh failures
- `GraphApi { status, message }` -- Microsoft Graph API errors with HTTP status
- `Subscription(String)` -- subscription lifecycle errors
- `Tunnel(String)` -- cloudflared process errors
- `UrlParse` -- wraps `url::ParseError`
- `Other(String)` -- catch-all

A type alias `Result<T> = std::result::Result<T, TramsError>` is provided for convenience.

### 4.3 Data Models (`models.rs`)

All models use `#[serde(rename_all = "camelCase")]` to match the Microsoft Graph API's JSON conventions. The models are:

**Core entities:**
- `User` -- id, displayName, userPrincipalName, mail
- `Team` -- id, displayName, description
- `Channel` -- id, displayName, description, membershipType, plus a `#[serde(skip)]` field `team_id` populated manually after deserialization
- `Chat` -- id, topic, chatType (enum: OneOnOne/Group/Meeting/Unknown), timestamps, members list
- `ChatMember` -- id, displayName, userId, email, roles
- `Message` -- comprehensive model with id, replyToId, from (user or application), body (content + contentType), timestamps, messageType, subject, importance, mentions, attachments, replies, reactions

**Identity types:**
- `MessageFrom` -- contains optional `UserIdentity` and `ApplicationIdentity`
- `UserIdentity` / `ApplicationIdentity` -- id, displayName, identity type

**Message sub-types:**
- `MessageBody` -- contentType (text/html) + content
- `Mention` -- id, mentionText, mentioned entity
- `Attachment` -- id, contentType, name, contentUrl
- `ChatMessageReaction` -- reactionType, user, timestamp

**API infrastructure:**
- `GraphResponse<T>` -- generic paginated response wrapper with `value: Vec<T>` and `@odata.nextLink`
- `Subscription` -- webhook subscription with resource, changeType, notificationUrl, expiration, clientState, lifecycleNotificationUrl
- `ChangeNotificationCollection` / `ChangeNotification` / `ResourceData` -- incoming webhook notification structures
- `DeviceCodeResponse` -- device code flow response (deviceCode, userCode, verificationUri, expiresIn, interval, message)
- `TokenResponse` -- OAuth token with accessToken, refreshToken, expiresIn, obtainedAt; includes `is_expired()` method that accounts for a 60-second buffer

### 4.4 Authentication (`auth.rs`)

The `AuthManager` struct handles the full OAuth2 lifecycle with Microsoft Entra ID (Azure AD):

**Device code flow:**
1. `start_device_code_flow()` -- POSTs to `/{tenant}/oauth2/v2.0/devicecode` with the client_id and requested scopes, returns a `DeviceCodeResponse` containing a user code and verification URI
2. `poll_for_token()` -- repeatedly polls the token endpoint at the specified interval until the user authorizes or the code expires. Handles `authorization_pending` and `slow_down` responses correctly.

**Token management:**
- `load_cached_token()` -- reads cached token from disk (`~/.cache/trams/token.json`); if expired, attempts refresh
- `access_token()` -- returns a valid access token, auto-refreshing if needed using `RwLock` for concurrent access
- `refresh_token()` -- exchanges a refresh token for a new access token
- `save_token()` -- persists token to disk as pretty-printed JSON

**Scopes requested:**
```
User.Read Team.ReadBasic.All Channel.ReadBasic.All
ChannelMessage.Read.All ChannelMessage.Send Chat.ReadWrite
ChatMessage.Read ChatMessage.Send offline_access
```

All scopes are delegated (user-context), free-tier only. `offline_access` enables refresh tokens.

**Key design decisions:**
- Uses `RwLock<Option<TokenResponse>>` for thread-safe token access
- Constructs authority URL dynamically: `https://login.microsoftonline.com/{tenant}/oauth2/v2.0`
- Defaults to `"common"` tenant (multi-tenant support)
- Token expiry check includes a 60-second buffer before actual expiration

### 4.5 HTTP Client (`client.rs`)

The `GraphClient` struct wraps `reqwest::Client` with Microsoft Graph API specifics:

**Base URL:** `https://graph.microsoft.com/v1.0`

**Methods:**
- `get<T>(path)` -- authenticated GET returning deserialized JSON
- `post<T, B>(path, body)` -- authenticated POST with JSON body
- `patch<T, B>(path, body)` -- authenticated PATCH with JSON body
- `post_no_content<B>(path, body)` -- POST expecting 204 No Content (used for reactions)
- `delete(path)` -- authenticated DELETE
- `get_all_pages<T>(path)` -- auto-pagination: follows `@odata.nextLink` to fetch all pages

**Rate limiting:**
- On HTTP 429 (Too Many Requests), retries up to 3 times
- Respects the `Retry-After` header; falls back to exponential backoff (2^(retries+1) seconds)

**URL building:**
- If path starts with `https://`, uses it as-is (for pagination next links)
- Otherwise prepends `https://graph.microsoft.com/v1.0`

### 4.6 Teams & Channels API (`teams.rs`)

Three endpoints as methods on `GraphClient`:
- `me()` -- `GET /me` -- current user profile
- `list_joined_teams()` -- `GET /me/joinedTeams` -- all teams (paginated)
- `list_channels(team_id)` -- `GET /teams/{id}/channels` -- all channels in a team; manually populates `channel.team_id` since the API doesn't include it

### 4.7 Chats API (`chats.rs`)

Two endpoints:
- `list_chats()` -- `GET /me/chats?$expand=members` -- all chats with member expansion, sorted by `lastUpdatedDateTime` descending
- `list_chat_members(chat_id)` -- `GET /chats/{id}/members` -- member listing

### 4.8 Messages API (`messages.rs`)

**Reading:**
- `list_channel_messages(team_id, channel_id)` -- `GET /teams/{id}/channels/{id}/messages?$top=50&$expand=replies` -- fetches up to 50 messages with inline replies; flattens the response so each top-level message is followed by its time-sorted replies
- `list_message_replies(team_id, channel_id, message_id)` -- gets all replies to a specific message
- `list_chat_messages(chat_id)` -- `GET /chats/{id}/messages?$top=50`

**Sending:**
- `send_channel_message(team_id, channel_id, content)` -- POST plain text message to channel
- `send_channel_reply(team_id, channel_id, message_id, content)` -- POST reply to a thread
- `send_chat_message(chat_id, content)` -- POST message to chat

**Reactions:**
- `set_reaction(resource_path, reaction_type)` -- POST to `{resource}/setReaction`
- `unset_reaction(resource_path, reaction_type)` -- POST to `{resource}/unsetReaction`

All message sends use `contentType: "text"` -- HTML authoring is not supported.

### 4.9 Webhook Subscriptions (`subscriptions.rs`)

The `SubscriptionManager` manages the lifecycle of Graph API change notification subscriptions:

**`SubscriptionTarget` enum:**
- `ChannelMessages { team_id, channel_id }` -- maps to resource `/teams/{id}/channels/{id}/messages`
- `ChatMessages { chat_id }` -- maps to resource `/chats/{id}/messages`

**Functionality:**
- `subscribe(client, target)` -- creates a subscription with 3-hour expiry, `"created"` change type, and a lifecycle notification URL
- `renew_all(client)` -- PATCHes all active subscriptions to extend their expiration by 3 hours
- `unsubscribe_all(client)` -- DELETEs all active subscriptions (cleanup on exit)
- `handle_notification(notification)` -- validates `clientState` and broadcasts via `tokio::sync::broadcast` channel
- `resolve_target(subscription_id)` -- maps a subscription ID back to its `SubscriptionTarget`
- `subscribe_events()` -- returns a new broadcast receiver for downstream consumers

**Security:** Uses a `client_state` string (`trams-{unix_timestamp}`) to validate incoming notifications, rejecting any with a mismatched state.

### 4.10 Webhook Server (`webhook.rs`)

An `axum`-based HTTP server that receives Microsoft Graph change notifications:

**Routes:**
- `GET /webhook` -- subscription validation (responds with `validationToken` query parameter)
- `POST /webhook` -- receives change notification payloads; also handles POST-based validation
- `GET /lifecycle` -- lifecycle event validation
- `POST /lifecycle` -- lifecycle notifications (subscriptionRemoved, reauthorizationRequired, missed)

**Key behaviors:**
- Validation: echoes back the `validationToken` query parameter with 200 OK (required by MS Graph subscription creation)
- Notification handling: deserializes `ChangeNotificationCollection` JSON, forwards each notification to the `SubscriptionManager`
- Binds to `127.0.0.1:{port}` (localhost only)
- Runs in a `tokio::spawn`ed task so it doesn't block the main event loop

### 4.11 Cloudflare Tunnel (`tunnel.rs`)

The `CloudflareTunnel` struct manages a `cloudflared` child process that provides a public HTTPS endpoint to the local webhook server:

**Startup flow:**
1. Spawns `cloudflared tunnel --url http://localhost:{port}` with piped stderr
2. Reads stderr line-by-line looking for a `*.trycloudflare.com` URL
3. Times out after 30 seconds if no URL is found
4. Spawns a background task to keep reading stderr (prevents pipe blocking)

**Key features:**
- Uses `kill_on_drop(true)` for automatic cleanup
- Provides `webhook_url()` helper that appends `/webhook` to the public URL
- `is_running()` checks child process status
- `Drop` implementation calls `start_kill()` as a safety net
- No Cloudflare account required -- uses the free "trycloudflare" quick tunnel feature

---

## 5. The `trams-tui` Crate (Binary)

### 5.1 Module Map

```
trams-tui/src/
+-- main.rs              # Entry point, event loop, action handlers
+-- app.rs               # Application state (App struct)
+-- event.rs             # Terminal event polling
+-- keybindings.rs       # Key-to-action mapping
+-- config.rs            # Config file handling
+-- ui/
    +-- mod.rs           # Module declarations
    +-- layout.rs        # Main layout renderer
    +-- sidebar.rs       # Sidebar panel
    +-- messages.rs      # Message display area
    +-- input.rs         # Message input bar
    +-- statusbar.rs     # Header + status bars
    +-- switcher.rs      # Channel switcher overlay
    +-- help.rs          # Help overlay
    +-- reaction_picker.rs  # Reaction emoji picker overlay
```

### 5.2 Application State (`app.rs`)

The `App` struct is the central state container (~534 lines):

**Core state:**
- `running: bool` -- controls the main loop
- `mode: AppMode` -- Normal, Input, ChannelSwitcher, MessageSelect, ReactionPicker, Help
- `focus: Focus` -- Sidebar or Messages
- `input_mode: InputMode` -- SingleLine or MultiLine

**Data:**
- `user: Option<User>` -- current authenticated user
- `teams: Vec<TeamNode>` -- teams with their channels and collapse state
- `chats: Vec<Chat>` -- 1:1 and group chats
- `messages: Vec<Message>` -- messages in the active conversation
- `active: ActiveConversation` -- currently selected Channel/Chat/None

**Sidebar state:**
- `sidebar_index: usize` -- cursor position
- `sidebar_items: Vec<SidebarItem>` -- flattened list of renderable items (TeamHeader, Channel, ChatSection, Chat)

**Message view:**
- `message_scroll: usize` -- scroll offset
- `selected_message: Option<usize>` -- selected message index (in MessageSelect mode)
- `collapsed_threads: HashSet<String>` -- set of parent message IDs whose threads are collapsed

**Input:**
- `input_buffer: String` -- current text being typed
- `input_cursor: usize` -- byte-level cursor position (handles UTF-8 correctly)

**Channel switcher:**
- `switcher_query: String` -- fuzzy search text
- `switcher_index: usize` -- selected result
- `switcher_results: Vec<SidebarItem>` -- filtered results

**Reactions:**
- `reaction_target: Option<usize>` -- message index being reacted to
- `reaction_index: usize` -- which emoji is selected in the picker
- Six available reactions: like, heart, laugh, surprised, sad, angry

**Unread tracking:**
- `unread: HashSet<String>` -- set of channel/chat IDs with unread messages

**Stats:**
- `last_event_time: Option<DateTime<Utc>>` -- timestamp of last webhook event
- `event_count: usize` -- total webhook events received
- `total_messages_sent: usize` -- counter of sent messages

**Layout areas:**
- `area_sidebar: Rect`, `area_messages: Rect`, `area_input: Rect` -- stored after each render for mouse hit-testing

**Key methods:**
- `rebuild_sidebar()` -- flattens teams/channels/chats into the sidebar item list, respecting collapse states
- `sidebar_up/down()` -- cursor navigation
- `toggle_collapse()` -- toggles team expansion in sidebar
- `select_sidebar_item()` -- resolves current selection to `ActiveConversation`
- `input_insert/backspace/delete/left/right()` -- text editing with proper UTF-8 byte boundary handling
- `active_name()` -- returns human-readable name of current conversation
- `resolve_parent_message_id(index)` -- finds the thread parent for reply targeting
- `toggle_thread_collapse(msg_index)` -- collapses/expands a message thread
- `visible_messages()` -- returns messages filtered by thread collapse state, with hidden reply counts
- `update_switcher_results()` -- case-insensitive substring search over channels and chats

### 5.3 Main Entry Point (`main.rs`)

The `main()` function orchestrates the full application lifecycle in ~773 lines:

**Startup sequence:**
1. Parse CLI args (`--config`, `--log-level`)
2. Initialize tracing subscriber (logs to stderr)
3. Load config from `~/.config/trams/config.toml` or custom path
4. Validate that `client_id` is set
5. Create `AuthManager` and attempt to load cached token
6. If no cached token, run device code flow (displays code on stderr)
7. Create `GraphClient`
8. Start Cloudflare tunnel (if `enable_tunnel` is true)
9. Create `SubscriptionManager` with the webhook URL
10. Start webhook HTTP server
11. Initialize terminal (raw mode, alternate screen, mouse capture)
12. Create `App` state
13. Load initial data (user profile, teams, channels, chats) in parallel
14. Spawn background subscription renewal task
15. Spawn notification forwarder (bridges broadcast channel to mpsc)
16. Enter main event loop

**Main event loop:**
- Renders UI each iteration via `terminal.draw()`
- Non-blocking check for webhook notifications via `try_recv()`
- Polls for terminal events (key presses, mouse events, resize) with 100ms tick rate
- Dispatches key events through the keybinding resolver to `handle_action()`
- Dispatches mouse events to `handle_mouse()`

**Action handler:**
The `handle_action()` function (210+ lines) maps `Action` variants to state mutations and async operations. Notable patterns:
- `Action::Select` has complex branching depending on current mode (ReactionPicker, ChannelSwitcher, or normal Sidebar selection)
- `Action::SendMessage` handles both entering input mode (`i` in normal mode) and actually sending (Enter in input mode), including thread replies
- Message sending supports both channel messages and chat messages via `send_message()` helper

**Conversation switching:**
`switch_conversation()` clears messages, shows a loading state, immediately redraws the terminal, fetches messages, and spawns a background task to subscribe to webhook notifications for the new conversation.

**Webhook notification handling:**
`handle_webhook_notification()` resolves which conversation a notification belongs to. If it's the active conversation, messages are refreshed. If it's a different conversation, it's marked as unread.

**Background tasks:**
- Subscription renewal runs every 2.5 hours (subscriptions expire at 3 hours)
- Notification forwarder bridges the broadcast channel (from webhook server) to an mpsc channel (for the main loop), handling lag gracefully

**Cleanup:**
On exit: unsubscribes all webhook subscriptions, disables raw mode, restores the terminal.

### 5.4 Event Handling (`event.rs`)

Minimal event abstraction (~42 lines):

- `Event` enum: Key, Mouse, Resize, Tick
- `EventHandler` wraps `crossterm::event::poll()` with a configurable tick rate
- Synchronous polling (not async) -- suitable for the single-threaded UI loop

### 5.5 Keybindings (`keybindings.rs`)

Defines an `Action` enum with 24 variants and a `resolve()` function that maps `KeyEvent` to `Action` based on current mode:

**Global bindings (all modes):**
- `Ctrl+Q` -- Quit
- `Ctrl+H` -- Toggle help

**Normal mode:**
- `j/k/Up/Down` -- navigate
- `Enter/Right` -- select
- `Esc` -- go back
- `Tab` -- toggle focus
- `i` -- enter input mode
- `Left` -- toggle team collapse
- `Ctrl+N/P` -- next/previous channel
- `Ctrl+G` -- channel switcher
- `Ctrl+S` -- message select mode
- `Alt+A` -- next unread (defined but not implemented)
- `PageUp/PageDown` -- scroll messages

**Input mode:**
- `Enter` -- send message
- `Esc` -- cancel
- `Alt+E` -- toggle multi-line
- `Backspace/Delete` -- delete characters
- `Left/Right` -- cursor movement
- `Home/End` or `Ctrl+A/E` -- line start/end
- Any char -- insert

**Channel switcher mode:**
- `Esc` -- cancel
- `Enter` -- select
- `Up/Down` -- navigate results
- `Backspace` -- delete query char
- Any char -- append to query

**Message select mode:**
- `Esc/q` or `Ctrl+C` -- exit
- `j/k/Up/Down` -- navigate messages
- `r` -- reply
- `e` -- react (emoji picker)
- `Left/c` -- toggle thread collapse
- `PageUp/PageDown` -- scroll

**Reaction picker mode:**
- `Esc` -- cancel
- `Enter` -- confirm
- `Left/Right` or `h/l` -- navigate emoji options

**Help mode:**
- Any key -- close help overlay

### 5.6 Configuration (`config.rs`)

The `Config` struct with serde defaults:

| Field | Type | Default | Description |
|---|---|---|---|
| `client_id` | String | `""` | Azure AD app client ID (required) |
| `tenant_id` | String | `"common"` | Azure AD tenant (multi-tenant by default) |
| `webhook_port` | u16 | `43891` | Local webhook server port |
| `enable_tunnel` | bool | `true` | Enable Cloudflare tunnel |
| `log_level` | String | `"info"` | Logging verbosity |
| `sidebar_width` | u16 | `24` | Sidebar width (currently unused -- layout calculates dynamically) |

Config path: `~/.config/trams/config.toml` (via `dirs::config_dir()`).

### 5.7 UI Rendering

#### Layout (`layout.rs`)

Matterhorn-inspired 4-row, 2-column layout:

```
+---------------------------------------------------+
| Header bar (1 row)                                |
+-------------+-------------------------------------+
| Sidebar     | Messages                            |
| (25% width, | (remaining width)                   |
|  20-40 cols) |                                    |
+-------------+-------------------------------------+
| Input bar (3 rows)                                |
+---------------------------------------------------+
| Status bar (1 row)                                |
+---------------------------------------------------+
```

Sidebar width is dynamically calculated as 25% of terminal width, clamped between 20 and 40 columns. After rendering the four panels, overlays (channel switcher, reaction picker, help) are drawn on top.

Layout areas are stored in `App` for mouse hit-testing.

#### Sidebar (`sidebar.rs`)

Renders the flat `sidebar_items` list with visual differentiation:
- **Team headers:** `+`/`-` collapse indicator (yellow) + bold white name
- **Channels:** indented with `#` prefix (dark gray), channel name; unread channels shown in orange with `*` prefix and bold
- **Chat section header:** "CHATS" in yellow bold
- **Chats:** indented with member names; unread in orange bold
- Selected item highlighted with dark gray background when sidebar is focused
- Border color: cyan when focused, dark gray otherwise

#### Messages (`messages.rs`)

Renders messages with:
- **Thread structure:** replies indented with `  ` and prefixed with `↳`
- **Timestamps:** `[HH:MM]` format in dark gray
- **Sender names:** cyan for top-level, blue for replies, bold
- **Collapse indicators:** `[▸]`/`[▾]` for messages with replies
- **Hidden reply count:** "(+N more)" in yellow italic when a thread is collapsed
- **Reactions:** rendered below message content as emoji + count in yellow
- **Reply target highlighting:** subtle background (RGB 40,40,60) on the parent message when composing a reply
- **Message select mode:** selected message gets dark gray background
- **Scroll behavior:** newest messages at the bottom; scroll offset counts from the bottom up
- **HTML stripping:** naive `strip_html()` function that removes tags, extracts `alt` attributes (for emoji), and decodes common HTML entities (`&amp;`, `&lt;`, `&gt;`, `&quot;`, `&#39;`, `&nbsp;`)

#### Input (`input.rs`)

- Shows `> ` prompt when in input mode, `  ` otherwise
- Placeholder text "Press 'i' to type a message" when empty and not in input mode
- Border turns green in input mode, dark gray otherwise
- Title shows "Replying to {name}..." when in reply context
- Cursor is positioned accurately using `frame.set_cursor_position()`

#### Status Bar (`statusbar.rs`)

**Header bar (top):**
- App name "Trams" in cyan bold
- User principal name (email)
- Connection status: "Connected" (green) or "Disconnected" (red)
- Message count and sent counter
- Unread count (yellow, when > 0)
- Last webhook event timestamp with "ago" formatting

**Status bar (bottom):**
- Mode indicator: NORMAL (blue), INSERT (green), SWITCH (yellow), SELECT (magenta), REACT (yellow), HELP (cyan)
- Contextual hint text showing available keybindings for the current mode

#### Channel Switcher (`switcher.rs`)

A centered popup overlay (50% x 50% of terminal):
- Search input with `> ` prompt
- Filtered list of channels/chats matching the query
- Selected item highlighted in bold white on dark gray
- Channels prefixed with `#`, chats shown by name

#### Help Overlay (`help.rs`)

A centered popup (44 x 34 characters) with categorized keybinding reference:
- Sections: GLOBAL, NAVIGATION, MESSAGING, MESSAGE SELECT, MOUSE
- Key names in yellow, descriptions in white
- "Press any key to close" hint in dark gray

#### Reaction Picker (`reaction_picker.rs`)

A small popup positioned in the lower third of the screen:
- Displays 6 emoji options: thumbs up, heart, laugh, surprised, sad, angry
- Selected emoji is yellow, bold, and underlined
- Left/right to navigate, Enter to confirm, Esc to cancel

### 5.8 Mouse Support

Full mouse support including:
- **Left click on sidebar:** focuses sidebar and selects clicked item (opens conversation)
- **Left click on messages:** focuses messages and enters message select mode at approximate click position
- **Left click on input:** enters input mode
- **Scroll up/down in messages:** adjusts message scroll offset by 3 lines
- **Scroll up/down in sidebar:** moves sidebar selection

Mouse hit-testing uses the `area_sidebar`, `area_messages`, and `area_input` rects stored during layout rendering.

---

## 6. Microsoft Graph API Usage

### 6.1 Endpoints Used (All Free Tier)

| Endpoint | HTTP | Purpose |
|---|---|---|
| `/me` | GET | Current user profile |
| `/me/joinedTeams` | GET | List joined teams |
| `/teams/{id}/channels` | GET | List channels |
| `/teams/{id}/channels/{id}/messages` | GET | List channel messages |
| `/teams/{id}/channels/{id}/messages/{id}/replies` | GET | List replies |
| `/teams/{id}/channels/{id}/messages` | POST | Send channel message |
| `/teams/{id}/channels/{id}/messages/{id}/replies` | POST | Send reply |
| `/me/chats` | GET | List chats |
| `/chats/{id}/messages` | GET | List chat messages |
| `/chats/{id}/messages` | POST | Send chat message |
| `/chats/{id}/members` | GET | List chat members |
| `/subscriptions` | POST | Create webhook subscription |
| `/subscriptions/{id}` | PATCH | Renew subscription |
| `/subscriptions/{id}` | DELETE | Remove subscription |
| `{resource}/setReaction` | POST | Add reaction |
| `{resource}/unsetReaction` | POST | Remove reaction |

### 6.2 Metered APIs Explicitly Avoided

- `/chats/getAllMessages` -- export all chats (metered)
- `/teams/getAllMessages` -- export all teams messages (metered)
- Change notifications on `getAllMessages` resources

### 6.3 Webhook Subscription Lifecycle

1. Local HTTP server starts on `127.0.0.1:{port}`
2. Cloudflare tunnel provides a public `*.trycloudflare.com` URL
3. Subscriptions are created with `notificationUrl` pointing to the tunnel
4. Subscriptions use `"created"` change type (new messages only)
5. Expiration is set to 3 hours; `lifecycleNotificationUrl` is required for > 1 hour
6. Background task renews all subscriptions every 2.5 hours
7. On shutdown, all subscriptions are explicitly deleted

---

## 7. Testing

### 7.1 Test Coverage

**`trams-api/tests/models_test.rs` (299 lines, 12 tests):**
- Deserialization tests for all major model types: User, Team, Channel, Chat (all types), Message (plain, HTML, mentions, application-sent), GraphResponse (with/without pagination), TokenResponse (expiry check), Subscription, ChangeNotification, ChatMember

**`trams-api/tests/webhook_test.rs` (120 lines, 5 tests):**
- `SubscriptionManager` notification handling (valid + bad client state)
- Event broadcasting via the broadcast channel
- Webhook server startup and validation endpoint
- Webhook server notification acceptance (end-to-end HTTP test)

**`trams-tui/tests/app_test.rs` (34 lines, 3 tests):**
- Basic model deserialization (Team, Channel, Chat types)

### 7.2 Testing Approach

The tests focus on:
- **Correctness of JSON deserialization** -- critical since all data comes from MS Graph API
- **Webhook infrastructure** -- the most complex async component, tested end-to-end
- **Token expiry logic** -- security-critical boundary

No mocking framework is used. The webhook tests use actual HTTP requests to the locally-bound server.

---

## 8. CI/CD

### 8.1 GitHub Actions (`ci.yml`)

Triggers: push to `main`, pull requests to `main`.

**Jobs (5 total):**

1. **Check** -- `cargo check --workspace`
2. **Clippy** -- `cargo clippy --workspace --all-targets -- -D warnings` (warnings are errors)
3. **Format** -- `cargo fmt --all -- --check`
4. **Test** -- `cargo test --workspace`
5. **Build Release** -- (depends on all 4 above) builds release binary, uploads as artifact
6. **Docker** -- (depends on check/clippy/fmt/test) builds Docker image (no push)

Environment: `RUSTFLAGS="-Dwarnings"` ensures compiler warnings are treated as errors.

Uses `Swatinem/rust-cache@v2` for dependency caching and `dtolnay/rust-toolchain@stable` for Rust installation.

Artifacts: Linux x86_64 release binary uploaded as `trams-x86_64-unknown-linux-gnu`.

### 8.2 Docker

Multi-stage Dockerfile:

1. **Builder stage** (`rust:latest`):
   - Copies only Cargo manifests first and builds dummy sources to cache dependencies
   - Then copies actual source and builds release binary
2. **Runtime stage** (`gcr.io/distroless/cc-debian12`):
   - Minimal image with only the binary and CA certificates
   - No shell, no package manager -- distroless

---

## 9. Notable Design Patterns & Specifics

### 9.1 Async Architecture

- The main event loop is synchronous (crossterm event polling) but runs inside a tokio async runtime
- Async operations (API calls, webhook subscriptions) are spawned via `tokio::spawn` or awaited directly in the action handler
- The webhook server and notification forwarder run as background tasks
- The notification forwarder bridges `broadcast::Receiver` to `mpsc::Sender`, which is then polled non-blockingly in the main loop via `try_recv()`

### 9.2 UTF-8 Cursor Handling

The input buffer cursor operates at the byte level but properly handles multi-byte UTF-8 characters using `char_indices()` for navigation. Both forward and backward cursor movement find the correct character boundaries.

### 9.3 Thread Visualization

Channel messages with replies are handled as a flat list where replies follow their parent. The `visible_messages()` method implements thread collapsing: when a thread is collapsed, only the parent message and the first reply (with a "+N more" indicator) are shown. Thread collapse state is toggled with `Left` arrow or `c` in message select mode.

### 9.4 Unread Tracking

Simple set-based unread tracking: when a webhook notification arrives for a non-active conversation, its ID is added to the `unread` HashSet. When the user switches to that conversation, it's removed. Unread indicators appear in the sidebar and header bar.

### 9.5 HTML Content Handling

MS Teams messages can have `contentType: "html"`. The TUI includes a naive HTML stripper that:
- Removes all HTML tags
- Extracts `alt` attributes (preserving emoji text)
- Decodes 6 common HTML entities

This is intentionally simple -- no external HTML parsing library is used.

### 9.6 Parallel Data Loading

Initial data loading uses `tokio::join!` to fetch user profile, teams, and chats concurrently. Channel loading uses `JoinSet` to fetch all team channels in parallel, then sorts results to maintain order.

---

## 10. Incomplete / Planned Features

Based on the plan.md checklist, these items are marked incomplete:

- **Unread indicators** in sidebar (partially implemented -- `*` prefix exists but no server-side unread state)
- **Visual distinction for own messages** (no differentiation between own and others' messages)
- **Reply threading** with indented replies (implemented in display, but not fully as described in plan)
- **Input history** (up/down arrow for previous messages)
- **Channel switcher fuzzy search** (`Ctrl+G` -- implemented as substring match, not true fuzzy search)
- **Configurable theme and keybindings** (hardcoded colors and bindings)
- **Alt+A jump to next unread** (action defined but handler is a no-op)

---

## 11. Potential Considerations

1. **Single-threaded UI rendering:** The main loop is synchronous with async operations mixed in. Long-running API calls in `handle_action()` (e.g., `switch_conversation()` fetches messages synchronously before returning control) could cause brief UI freezes. However, the immediate redraw before fetching mitigates this for the common case.

2. **No offline support:** All data is fetched live from the API. No local message caching or persistence beyond the auth token.

3. **Plain text only:** Messages are sent as `contentType: "text"`. Rich formatting (bold, italic, code blocks) is not supported for outgoing messages.

4. **Token in cleartext:** The OAuth token is stored as plain JSON at `~/.cache/trams/token.json`. No encryption or keychain integration.

5. **Message limit:** Channel messages are fetched with `$top=50` without pagination. Long channel histories beyond 50 messages are not accessible.

6. **No attachment support:** Attachments are modeled but not rendered or downloadable.

7. **Cloudflare tunnel dependency:** Real-time notifications require `cloudflared` to be installed. Without it, the app still works but doesn't receive live updates.
