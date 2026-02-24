# Trams

/trɑːms/ — Swedish for "nonsense"

A terminal user interface (TUI) for Microsoft Teams, inspired by [Matterhorn](https://github.com/matterhorn-chat/matterhorn).

Trams connects to Microsoft Teams via the Graph API using your work or school (Microsoft Entra ID) account. It supports reading and sending messages in team channels and 1:1/group chats, with real-time notifications via webhooks.

![Trams screenshot](assets/screenshot.svg)

## Features

- **Device code authentication** — sign in via the Microsoft device code flow using your own Azure AD app registration
- **Teams & channels** — browse all your joined teams and their channels
- **1:1 and group chats** — view and participate in personal chats
- **Send messages** — compose and send messages to channels and chats
- **Edit & delete messages** — edit or delete your own messages (Matterhorn-style `e`/`d` keys)
- **Reactions** — react to messages with emoji
- **Reply threading** — reply to threads with collapsible thread display
- **Yank to clipboard** — copy message content via OSC 52 (works in most modern terminals)
- **URL opening** — open URLs found in messages with your system browser
- **Input history** — recall previous messages with Up/Down arrow keys
- **Word navigation** — jump by word with Ctrl+Left/Right or Alt+B/F
- **Channel switcher** — fuzzy-search channels and chats with Ctrl+G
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
cargo build --release -p trams-tui
```

The binary will be at `target/release/trams`.

### Docker

```bash
docker build -t trams .
docker run -it trams
```

## Usage

```bash
# Run with defaults
trams

# Or via cargo
cargo run -p trams-tui

# With options
trams --config /path/to/config.toml --log-level debug
```

### First run

Before launching, you need to register an Azure AD app and add the client ID to your config. Follow the steps below.

#### 1. Navigate to App registrations

Open the [Azure portal App registrations blade](https://portal.azure.com/#blade/Microsoft_AAD_RegisteredApps/ApplicationsListBlade). Sign in with your work or school account if prompted.

#### 2. Register a new application

Click **New registration** and fill in:

- **Name** — anything you like, e.g. `Trams Teams TUI`
- **Supported account types** — select **Accounts in any organizational directory (Any Microsoft Entra ID tenant – Multitenant)**. This is recommended so you can sign in from any org. If you only need access within a single tenant, choose *Single tenant* instead.
- **Redirect URI** — you can leave this blank (the device code flow does not use a redirect)

Click **Register**.

#### 3. Copy the Application (client) ID

After registration you land on the app's **Overview** page. Copy the **Application (client) ID** (a UUID) — you will need it for the config file.

#### 4. API permissions

Go to **API permissions → Add a permission → Microsoft Graph → Delegated permissions** and add each of the following:

| Permission | Purpose |
|---|---|
| `User.Read` | Read your profile |
| `Team.ReadBasic.All` | List joined teams |
| `Channel.ReadBasic.All` | List channels in those teams |
| `ChannelMessage.Read.All` | Read channel messages |
| `ChannelMessage.ReadWrite` | Edit and delete channel messages |
| `ChannelMessage.Send` | Send channel messages |
| `Chat.ReadWrite` | List and manage chats |
| `ChatMessage.Read` | Read chat messages |
| `ChatMessage.Send` | Send chat messages |

After adding them all, click **Grant admin consent** if you are a tenant admin — otherwise ask your admin to consent, or users will be prompted individually on first sign-in.

#### 5. Enable public client flows

Go to **Authentication → Advanced settings** and set **Allow public client flows** to **Yes**, then click **Save**. This is required for the device code flow.

#### 6. No client secret needed

Trams uses the OAuth2 **device code flow**, which is designed for devices without a browser or with limited input. You do **not** need to create a client secret or certificate.

#### 7. Add to config

Create or edit `~/.config/trams/config.toml` and set your client ID:

```toml
client_id = "your-application-client-id"
```

Replace the value with the UUID you copied in step 3.

On first launch, Trams will display a code and a URL. Open the URL in any browser (even on another device), enter the code, and sign in with your work/school account. The token is cached at `~/.cache/trams/token.json` and will be refreshed automatically on subsequent runs.

## Configuration

Trams looks for a config file at `~/.config/trams/config.toml`:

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
trams --config /path/to/config.toml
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
| `Enter` | Send message (or save edit) |
| `Esc` | Return to normal mode |
| `Ctrl-a` / `Home` | Move cursor to start |
| `Ctrl-e` / `End` | Move cursor to end |
| `Ctrl-Left` / `Alt-b` | Move cursor one word left |
| `Ctrl-Right` / `Alt-f` | Move cursor one word right |
| `Up` / `Down` | Navigate input history |
| `Alt-e` | Toggle multi-line input |

### Message select mode

| Key | Action |
|---|---|
| `j` / `Down` | Next message |
| `k` / `Up` | Previous message |
| `r` | Reply to selected message |
| `e` | Edit your own message |
| `d` | Delete your own message |
| `y` | Yank (copy) message to clipboard |
| `o` | Open first URL in browser |
| `E` | React with emoji |
| `c` / `Left` | Collapse/expand thread |
| `Esc` / `q` | Return to normal mode |
| `PageUp` / `PageDown` | Scroll messages |

## How it works

Trams uses the [Microsoft Graph API](https://learn.microsoft.com/en-us/graph/overview) (free tier only, no paid/metered endpoints) to interact with Teams. Authentication uses the OAuth2 device code flow via Microsoft Entra ID — Trams displays a code that you enter at `https://microsoft.com/devicelogin` to sign in.

For real-time notifications, Trams starts a local HTTP server and uses [cloudflared](https://github.com/cloudflare/cloudflared) to expose it via a temporary public URL. Microsoft Graph sends webhook notifications to this URL when new messages arrive. Subscriptions are automatically renewed and cleaned up on exit.

## License

MIT
