# VHS tape for generating Trams demo screenshots / GIF.
# See: https://github.com/charmbracelet/vhs

Output demo.gif
Output demo.png

Set Shell "bash"
Set FontSize 14
Set Width 1200
Set Height 700
Set Theme "Dracula"
Set Padding 20
Set TypingSpeed 50ms

# Build and start trams-tui in demo mode.
# Since we can't authenticate in CI, we show the TUI with mock data.
# This tape is for local use: cargo run -p trams-tui -- --config demo-config.toml

Type "cargo run -p trams-tui --bin trams"
Enter
Sleep 3s

# Show the login prompt.
Screenshot demo-login.png
Sleep 2s

# The app would show the device code flow here.
# After auth, the TUI renders with teams/channels.

# Navigate the sidebar.
Type "j"
Sleep 500ms
Type "j"
Sleep 500ms
Type "j"
Sleep 500ms
Screenshot demo-sidebar.png

# Select a channel.
Enter
Sleep 1s
Screenshot demo-messages.png

# Type a message.
Type "i"
Sleep 300ms
Type "Hello from Trams!"
Sleep 500ms
Screenshot demo-input.png

# Send it.
Enter
Sleep 1s

# Switch focus.
Ctrl+q
