# Lag

A terminal user interface (TUI) for Microsoft Teams, inspired by [Matterhorn](https://github.com/matterhorn-chat/matterhorn).

Lag connects to Microsoft Teams via the Graph API using your work or school (Microsoft Entra ID) account. It supports reading and sending messages in team channels and 1:1/group chats, with real-time notifications via webhooks.

## Features

- **Zero-config authentication** — ships a default Azure AD app registration; just run and sign in with the device code flow
- **Teams & channels** — browse all your joined teams and their channels
- **1:1 and group chats** — view and participate in personal chats
- **Send messages** — compose and send messages to channels and chats
- **Real-time notifications** — receive new messages instantly via Microsoft Graph webhooks and a Cloudflare tunnel (no account required)
- **Vi-inspired keybindings** — navigate with `j`/`k`, enter insert mode with `i`, and more
- **Token caching** — OAuth tokens are persisted and automatically refreshed

## Requirements

- **Rust** (stable) — to build from source
- **A Microsoft work or school account** — personal Microsoft accounts are not supported
- **cloudflared** (optional) — for real-time webhook notifications; install from [cloudflare/cloudflared](https://github.com/cloudflare/cloudflared)

## Installation

### From source

```bash
cargo build --release -p lag-tui
```

The binary will be at `target/release/lag-tui`.

### Docker

```bash
docker build -t lag .
docker run -it lag
```

## Usage

```bash
# Run with defaults
lag-tui

# Or via cargo
cargo run -p lag-tui

# With options
lag-tui --config /path/to/config.toml --log-level debug
```

### First run

On first launch, Lag will print a URL and a code to your terminal:

```
To sign in, use a web browser to open https://microsoft.com/devicelogin
and enter the code XXXXXXXXX
```

Open that URL in a browser, enter the code, and sign in with your work/school account. The token is cached at `~/.cache/lag/token.json` and will be refreshed automatically on subsequent runs.

## Configuration

Lag looks for a config file at `~/.config/lag/config.toml`. All fields are optional:

```toml
# Azure AD application (client) ID.
# Only override if you registered your own app.
# client_id = "b4a8e779-14d1-4d2f-82eb-7c3fcd49b9f0"

# Local port for the webhook notification receiver.
# webhook_port = 43891

# Enable the Cloudflare tunnel for real-time notifications.
# Requires cloudflared to be installed.
# enable_tunnel = true

# Log level: trace, debug, info, warn, error
# log_level = "info"

# Sidebar width in terminal columns.
# sidebar_width = 24
```

You can also specify a custom config path:

```bash
lag-tui --config /path/to/config.toml
```

## Keybindings

### Global

| Key | Action |
|---|---|
| `Ctrl-q` | Quit |

### Normal mode

| Key | Action |
|---|---|
| `j` / `Down` | Move down |
| `k` / `Up` | Move up |
| `Enter` / `Right` | Select item |
| `Esc` | Go back |
| `Left` | Collapse/expand team |
| `Tab` | Toggle focus between sidebar and messages |
| `i` | Enter insert mode (compose a message) |
| `Ctrl-n` | Next channel/chat |
| `Ctrl-p` | Previous channel/chat |
| `Ctrl-s` | Enter message select mode |
| `PageUp` / `PageDown` | Scroll messages |

### Insert mode

| Key | Action |
|---|---|
| `Enter` | Send message |
| `Esc` | Return to normal mode |
| `Ctrl-a` / `Home` | Move cursor to start |
| `Ctrl-e` / `End` | Move cursor to end |
| `Alt-e` | Toggle multi-line input |

### Message select mode

| Key | Action |
|---|---|
| `j` / `Down` | Next message |
| `k` / `Up` | Previous message |
| `r` | Reply to selected message |
| `Esc` / `q` | Return to normal mode |
| `PageUp` / `PageDown` | Scroll messages |

## Layout

```
┌──────────────────────────────────────────────┐
│ Lag - user@contoso.com            Connected  │
├──────────────┬───────────────────────────────┤
│ Teams        │  #general - Engineering       │
│  ▾ Eng Team  │                               │
│    #general  │  [10:30] Alice                │
│    #random   │  Hey everyone!                │
│              │                               │
│  CHATS       │  [10:32] Bob                  │
│    Bob Smith │  Sounds good.                 │
│              │                               │
├──────────────┼───────────────────────────────┤
│              │ > type a message...           │
├──────────────┴───────────────────────────────┤
│ NORMAL  Tab: switch focus | i: compose       │
└──────────────────────────────────────────────┘
```

- **Header** — app name, logged-in user, connection status
- **Sidebar** — teams with collapsible channel lists, chats below
- **Messages** — conversation view with timestamps and sender names
- **Input** — message composition area (visible in insert mode)
- **Status bar** — current mode and available keybindings

## How it works

Lag uses the [Microsoft Graph API](https://learn.microsoft.com/en-us/graph/overview) (free tier only, no paid/metered endpoints) to interact with Teams. Authentication uses the OAuth2 device code flow via Microsoft Entra ID (Azure AD), which works for any tenant without additional configuration.

For real-time notifications, Lag starts a local HTTP server and uses [cloudflared](https://github.com/cloudflare/cloudflared) to expose it via a temporary public URL. Microsoft Graph sends webhook notifications to this URL when new messages arrive. Subscriptions are automatically renewed and cleaned up on exit.

## License

MIT
