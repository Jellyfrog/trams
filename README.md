```
╔══════════════════════════════════════════════════════════════╗
║                                                              ║
║                         T R A M S                            ║
║                                                              ║
║                  /trɑːms/ — "nonsense"                       ║
║                                                              ║
║           Terminal User Interface for Microsoft Teams         ║
║                                                              ║
║                     ┌─────────────┐                          ║
║                     │  ████  ████ │                          ║
║                     │  █  █  █    │                          ║
║                     │  █  █  ████ │                          ║
║                     │  █  █     █ │                          ║
║                     │  ████  ████ │                          ║
║                     │    ══════   │                          ║
║                     │   /      \  │                          ║
║                     └─────────────┘                          ║
║                                                              ║
║                        Art. 481.003.27                        ║
╚══════════════════════════════════════════════════════════════╝
```

> Inspired by [Matterhorn](https://github.com/matterhorn-chat/matterhorn). Designed in Sweden.

![Trams screenshot](assets/screenshot.svg)

---

## ⚠ VARNING / WARNING

```
 /!\     Läs hela instruktionen innan montering.
/ ! \    Read the entire manual before assembly.
‾‾‾‾‾
         Personal Microsoft accounts are NOT supported.
         You need a Microsoft work or school account.
```

---

## 📦 INNEHÅLL / CONTENTS

Before assembly, verify all parts are present.

```
 ┌──────────────────────────────────────────────────────┐
 │                                                      │
 │  A ×1   trams-api        Microsoft Graph API client  │
 │  B ×1   trams-tui        Terminal UI application     │
 │                                                      │
 └──────────────────────────────────────────────────────┘
```

### FUNKTIONER / FEATURES

```
 ☑ Device code authentication      ☑ Edit & delete messages
 ☑ Teams & channels browsing       ☑ Emoji reactions
 ☑ 1:1 and group chats             ☑ Reply threading
 ☑ Send messages                   ☑ Yank to clipboard (OSC 52)
 ☑ Channel switcher (fuzzy)        ☑ URL opening in browser
 ☑ Real-time webhook notifications ☑ Input history
 ☑ Vi-inspired keybindings         ☑ Token caching & auto-refresh
```

---

## 🔧 VERKTYG / TOOLS REQUIRED

```
  ┌─────┐
  │ 🦀  │  A. Rust (stable)              REQUIRED
  └─────┘

  ┌─────┐
  │ 🏢  │  B. Microsoft work/school      REQUIRED
  └─────┘     account (Entra ID)

  ┌─────┐
  │ ☁️  │  C. cloudflared                 OPTIONAL
  └─────┘     (for real-time notifications)
              github.com/cloudflare/cloudflared
```

---

## MONTERING / ASSEMBLY

### Steg 1 — BYGG / BUILD

Pick **one** method:

**1a) Från källkod / From source**

```bash
cargo build --release -p trams-tui
```

```
                    ┌──────────────────────┐
  cargo build ───►  │ target/release/trams │
                    └──────────────────────┘
```

**1b) Docker**

```bash
docker build -t trams .
docker run -it trams
```

---

### Steg 2 — REGISTRERA APP / REGISTER AZURE AD APP

```
  ┌─────────────────────────────────────────────┐
  │            portal.azure.com                  │
  │                                              │
  │    ┌──────────────────────────────┐          │
  │    │    App registrations         │          │
  │    │                              │          │
  │    │  [+ New registration]  ◄── KLICKA HÄR  │
  │    │                              │          │
  │    └──────────────────────────────┘          │
  └─────────────────────────────────────────────┘
```

Open the [Azure portal App registrations](https://portal.azure.com/#blade/Microsoft_AAD_RegisteredApps/ApplicationsListBlade). Sign in with your work or school account.

Click **New registration**:

| Fält / Field | Värde / Value |
|---|---|
| **Name** | Anything, e.g. `Trams Teams TUI` |
| **Supported account types** | **Accounts in any organizational directory (Multitenant)** |
| **Redirect URI** | Leave blank |

Click **Register**.

---

### Steg 3 — KOPIERA / COPY CLIENT ID

```
  ┌─────────────────────────────────────────┐
  │  Overview                               │
  │                                         │
  │  Application (client) ID:               │
  │  ┌─────────────────────────────────┐    │
  │  │  a1b2c3d4-e5f6-7890-abcd-1234  │◄── KOPIERA DETTA
  │  └─────────────────────────────────┘    │
  └─────────────────────────────────────────┘
```

Copy the **Application (client) ID** — you will need it in Steg 7.

---

### Steg 4 — BEHÖRIGHETER / API PERMISSIONS

Go to **API permissions → Add a permission → Microsoft Graph → Delegated permissions**.

```
  ┌────────────────────────────┬──────────────────────────────┐
  │  Permission                │  Purpose                     │
  ├────────────────────────────┼──────────────────────────────┤
  │  User.Read                 │  Read your profile           │
  │  Team.ReadBasic.All        │  List joined teams           │
  │  Channel.ReadBasic.All     │  List channels               │
  │  ChannelMessage.Read.All   │  Read channel messages       │
  │  ChannelMessage.ReadWrite  │  Edit/delete channel msgs    │
  │  ChannelMessage.Send       │  Send channel messages       │
  │  Chat.ReadWrite            │  List and manage chats       │
  │  ChatMessage.Read          │  Read chat messages          │
  │  ChatMessage.Send          │  Send chat messages          │
  └────────────────────────────┴──────────────────────────────┘
```

If you are a tenant admin, click **Grant admin consent**. Otherwise ask your admin, or users will be prompted individually.

---

### Steg 5 — AKTIVERA / ENABLE PUBLIC CLIENT FLOWS

```
  Authentication → Advanced settings

  Allow public client flows:   ( ) No  (●) Yes  ◄── VÄLJ YES

  [Save]  ◄── GLÖM INTE / DON'T FORGET
```

This is required for the device code flow.

---

### Steg 6 — INGEN HEMLIGHET / NO CLIENT SECRET

```
  ┌─────────────────────────────────────────────────┐
  │                                                 │
  │    Client secret:  ████ BEHÖVS INTE ████        │
  │                         NOT NEEDED              │
  │                                                 │
  │    Trams uses the device code flow.             │
  │    No secret or certificate required.           │
  │                                                 │
  └─────────────────────────────────────────────────┘
```

---

### Steg 7 — KONFIGURERA / CONFIGURE

Create `~/.config/trams/config.toml`:

```toml
client_id = "a1b2c3d4-e5f6-7890-abcd-1234"
```

```
              ┌────────┐
              │ Steg 3 │── paste your UUID here
              └────────┘
```

Full configuration options:

```toml
# Azure AD application (client) ID (required)
client_id = "your-app-client-id"

# Azure AD tenant ID (default: "common")
# tenant_id = "common"

# Local port for webhook receiver
# webhook_port = 43891

# Enable Cloudflare tunnel for real-time notifications
# Requires cloudflared installed
# enable_tunnel = true

# Log level: trace, debug, info, warn, error
# log_level = "info"

# Sidebar width in terminal columns
# sidebar_width = 24
```

---

### Steg 8 — STARTA / LAUNCH

```bash
trams
```

```
  ┌─────────────────────────────────────────┐
  │                                         │
  │   To sign in, use a web browser to      │
  │   open https://microsoft.com/devicelogin│
  │                                         │
  │   and enter the code:  ABC123DEF        │
  │                                         │
  └─────────────────────────────────────────┘
           │
           ▼
  Open URL in any browser ──► Enter code ──► Sign in
           │
           ▼
  Token cached at ~/.cache/trams/token.json
  (auto-refreshed on subsequent runs)
```

Other ways to run:

```bash
cargo run -p trams-tui                            # via cargo
trams --config /path/to/config.toml --log-level debug  # with options
```

---

## BRUKSANVISNING / OPERATING INSTRUCTIONS

### Tangentbord / Keybindings

**Globalt / Global**

```
  Ctrl-q ─────── Avsluta / Quit
```

**Normal läge / Normal mode**

```
  j / ↓  ─────── Move down            Tab ────── Toggle sidebar/messages
  k / ↑  ─────── Move up              i ──────── Insert mode (compose)
  Enter  ─────── Select item           Ctrl-n ─── Next channel/chat
  Esc    ─────── Go back               Ctrl-p ─── Previous channel/chat
  ←      ─────── Collapse/expand team  Ctrl-s ─── Message select mode
  PgUp/PgDn ─── Scroll messages
```

**Infoga läge / Insert mode**

```
  Enter ──────── Send message          Ctrl-a ─── Cursor to start
  Esc ────────── Return to normal      Ctrl-e ─── Cursor to end
  ↑ / ↓ ──────── Input history         Ctrl-←/Alt-b ── Word left
  Alt-e ──────── Toggle multi-line     Ctrl-→/Alt-f ── Word right
```

**Meddelandeväljare / Message select mode**

```
  j / k ──────── Navigate messages     y ──────── Yank (copy) to clipboard
  r ────────────  Reply to message      o ──────── Open URL in browser
  e ────────────  Edit your message     E ──────── React with emoji
  d ────────────  Delete your message   c / ← ─── Collapse/expand thread
  Esc / q ────── Return to normal      PgUp/PgDn ── Scroll
```

---

## HUR DET FUNGERAR / HOW IT WORKS

```
  ┌───────────┐     Graph API      ┌──────────────────┐
  │           │ ◄────────────────► │  Microsoft Teams  │
  │   TRAMS   │                    └──────────────────┘
  │           │     webhooks
  │  ┌─────┐  │ ◄──────────────── ┌──────────────────┐
  │  │ :)  │  │   cloudflared     │  Graph webhook    │
  │  └─────┘  │   tunnel          │  notifications    │
  └───────────┘                   └──────────────────┘
```

Trams uses the [Microsoft Graph API](https://learn.microsoft.com/en-us/graph/overview) (free tier only — no paid/metered endpoints).

Authentication uses the OAuth2 **device code flow** via Microsoft Entra ID — Trams displays a code that you enter at `https://microsoft.com/devicelogin`.

For real-time notifications, Trams starts a local HTTP server and uses [cloudflared](https://github.com/cloudflare/cloudflared) to expose it via a temporary public URL. Microsoft Graph sends webhook notifications when new messages arrive. Subscriptions are automatically renewed and cleaned up on exit.

---

## LICENS / LICENSE

MIT

---

```
 ┌──────────────────────────────────────────────────────┐
 │                                                      │
 │   Tack för att du valde TRAMS.                       │
 │   Thank you for choosing TRAMS.                      │
 │                                                      │
 │   ♻  Vänligen återvinn förpackningen.                │
 │      Please recycle the packaging.                   │
 │                                                      │
 │                          © Inter TRAMS Systems B.V.  │
 └──────────────────────────────────────────────────────┘
```
