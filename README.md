# Lag

A terminal user interface (TUI) for Microsoft Teams, inspired by [Matterhorn](https://github.com/matterhorn-chat/matterhorn).

Lag connects to Microsoft Teams via the Graph API using your work or school (Microsoft Entra ID) account. It supports reading and sending messages in team channels and 1:1/group chats, with real-time notifications via webhooks.

![Lag screenshot](assets/screenshot.svg)

## Features

- **Browser-based authentication** — sign in via your browser using your own Azure AD app registration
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

Before launching, you need to register an app in the [Azure portal](https://portal.azure.com/#blade/Microsoft_AAD_RegisteredApps/ApplicationsListBlade) and add the client ID to your config:

1. Register a new app (any name, single-tenant or multi-tenant)
2. Under **Authentication**, add a **Mobile and desktop** platform with redirect URI `http://localhost`
3. No client secret is needed (PKCE is used instead)
4. Under **API permissions**, add the Microsoft Graph delegated permissions listed below
5. Add `client_id = "your-app-id"` to `~/.config/lag/config.toml`

Required delegated permissions: `User.Read`, `Team.ReadBasic.All`, `Channel.ReadBasic.All`, `ChannelMessage.Read.All`, `ChannelMessage.Send`, `Chat.ReadWrite`, `ChatMessage.Read`, `ChatMessage.Send`.

On first launch, Lag will open your browser to the Microsoft login page. Sign in with your work/school account and the browser will redirect back to a local callback. The token is cached at `~/.cache/lag/token.json` and will be refreshed automatically on subsequent runs.

## Configuration

Lag looks for a config file at `~/.config/lag/config.toml`:

```toml
# Azure AD application (client) ID (required).
client_id = "your-app-client-id"

# Azure AD tenant ID. Defaults to "common" (any account type).
# tenant_id = "common"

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

## How it works

Lag uses the [Microsoft Graph API](https://learn.microsoft.com/en-us/graph/overview) (free tier only, no paid/metered endpoints) to interact with Teams. Authentication uses the OAuth2 authorization code flow with PKCE via Microsoft Entra ID, which opens your browser for a standard login experience.

For real-time notifications, Lag starts a local HTTP server and uses [cloudflared](https://github.com/cloudflare/cloudflared) to expose it via a temporary public URL. Microsoft Graph sends webhook notifications to this URL when new messages arrive. Subscriptions are automatically renewed and cleaned up on exit.

## License

MIT
