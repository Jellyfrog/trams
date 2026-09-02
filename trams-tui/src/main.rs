mod event;
mod keybindings;

use trams_tui::app;
use trams_tui::capture::{CapturedConversation, CapturedState, CapturedTeamNode};
use trams_tui::config;
use trams_tui::html;
use trams_tui::ui;

use std::io;
use std::sync::Arc;
use std::time::{Duration, Instant};

use clap::Parser;
use crossterm::event::{
    DisableMouseCapture, EnableMouseCapture, KeyEventKind, MouseButton, MouseEvent, MouseEventKind,
};
use crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
};
use crossterm::ExecutableCommand;
use ratatui::backend::CrosstermBackend;
use ratatui::layout::Position;
use ratatui::Terminal;
use tokio::sync::broadcast;
use tracing::{debug, error, info};
use trams_api::models::{ChangeNotification, Channel};
use trams_api::{
    AuthManager, CloudflareTunnel, GraphClient, LifecycleEvent, SubscriptionManager,
    SubscriptionTarget,
};

use crate::event::{Event, EventHandler};
use crate::keybindings::{resolve, Action};
use app::{
    ActiveConversation, App, AppMode, CachedImage, EditContext, Focus, ReplyContext,
    PRESENCE_TYPES, REACTION_TYPES,
};
use config::Config;

#[derive(Parser)]
#[command(name = "trams", about = "Terminal UI for Microsoft Teams")]
struct Cli {
    /// Path to config file.
    #[arg(short, long)]
    config: Option<String>,

    /// Log level (trace, debug, info, warn, error).
    /// Overrides `log_level` in the config file.
    #[arg(long)]
    log_level: Option<String>,

    /// Dump messages from a channel or chat and exit (for debugging).
    /// Format: "team_id:channel_id" for channels, or "chat_id" for chats.
    #[arg(long)]
    dump: Option<String>,

    /// Capture real API data (user, teams, channels, chats, messages) to a JSON file for offline rendering.
    #[arg(long)]
    capture: Option<String>,

    /// Anonymize captured data (scramble names, IDs, message content).
    #[arg(long, requires = "capture")]
    anonymize: bool,
}

/// Result of background auth polling.
enum AuthResult {
    Success,
    Error(String),
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();

    // Load the config first: it supplies the log level when --log-level is absent.
    let config: Config = if let Some(path) = &cli.config {
        let content = std::fs::read_to_string(path)?;
        toml::from_str(&content)?
    } else {
        Config::load()
    };

    let log_level = cli.log_level.as_deref().unwrap_or(&config.log_level);
    tracing_subscriber::fmt()
        .with_env_filter(log_level)
        .with_writer(io::stderr)
        .init();

    // --dump mode: fetch messages and print debug info, then exit.
    if let Some(ref target) = cli.dump {
        return dump_messages(&config, target).await;
    }

    // --capture mode: dump full state to JSON for offline rendering.
    if let Some(ref output_path) = cli.capture {
        return capture_state(&config, output_path, cli.anonymize).await;
    }

    // Initialize terminal first — before any auth checks.
    enable_raw_mode()?;
    io::stdout()
        .execute(EnterAlternateScreen)?
        .execute(EnableMouseCapture)?;
    let backend = CrosstermBackend::new(io::stdout());
    let mut terminal = Terminal::new(backend)?;

    // Create image picker after entering alternate screen (per ratatui-image docs).
    let picker = ratatui_image::picker::Picker::from_query_stdio()
        .unwrap_or_else(|_| ratatui_image::picker::Picker::halfblocks());

    // Run the app; always clean up terminal on exit.
    let result = run_app(&mut terminal, config, picker).await;

    // Disable mouse capture first, then drain any pending input events
    // before leaving raw mode to prevent escape codes leaking to the shell.
    io::stdout().execute(DisableMouseCapture)?;
    while crossterm::event::poll(std::time::Duration::from_millis(10))? {
        let _ = crossterm::event::read();
    }
    disable_raw_mode()?;
    io::stdout().execute(LeaveAlternateScreen)?;

    result
}

async fn run_app(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    config: Config,
    picker: ratatui_image::picker::Picker,
) -> anyhow::Result<()> {
    let mut app = App::new();
    app.config_path = Config::config_path().display().to_string();
    app.newest_bottom = config.newest_bottom;
    app.enable_images = config.enable_images;
    app.sidebar_width = config.sidebar_width;
    app.image_picker = Some(picker);
    app.load_read_state();

    // If client_id is empty, show Setup popup and exit on any key.
    if config.client_id.is_empty() {
        app.mode = AppMode::Setup;
        let event_handler = EventHandler::new(Duration::from_millis(100));

        while app.running {
            terminal.draw(|frame| ui::render(frame, &mut app))?;

            match event_handler.next()? {
                Event::Key(key) if key.kind == KeyEventKind::Press => {
                    let action = resolve(key, &app.mode);
                    if action == Action::Quit {
                        app.running = false;
                    }
                }
                _ => {}
            }
        }

        return Ok(());
    }

    // client_id is set — try cached token.
    let auth = Arc::new(AuthManager::new(&config.client_id, &config.tenant_id));
    let cached = auth.load_cached_token().await?;

    if cached {
        // Cached token is valid — go straight to normal mode.
        let client = Arc::new(GraphClient::new(auth));
        post_auth_startup(terminal, &mut app, client, &config).await?;
    } else {
        // No cached token — start device code flow and show auth popup.
        let dc = auth.start_device_code_flow().await?;

        app.mode = AppMode::Authenticating;
        app.auth_verification_uri = Some(dc.verification_uri.clone());
        app.auth_user_code = Some(dc.user_code.clone());

        // Spawn background auth polling task.
        let (auth_tx, mut auth_rx) = tokio::sync::mpsc::channel::<AuthResult>(1);
        let auth_clone = auth.clone();
        tokio::spawn(async move {
            match auth_clone.poll_for_token(&dc).await {
                Ok(()) => {
                    let _ = auth_tx.send(AuthResult::Success).await;
                }
                Err(e) => {
                    let _ = auth_tx.send(AuthResult::Error(e.to_string())).await;
                }
            }
        });

        // Auth event loop — wait for background polling to complete.
        let event_handler = EventHandler::new(Duration::from_millis(100));

        while app.running {
            terminal.draw(|frame| ui::render(frame, &mut app))?;

            // Check for auth completion (non-blocking).
            match auth_rx.try_recv() {
                Ok(AuthResult::Success) => {
                    // Auth succeeded — transition to normal mode.
                    let client = Arc::new(GraphClient::new(auth));
                    post_auth_startup(terminal, &mut app, client, &config).await?;
                    return Ok(());
                }
                Ok(AuthResult::Error(e)) => {
                    app.auth_error = Some(e);
                    // Stay in auth mode so user can see the error and quit.
                }
                Err(tokio::sync::mpsc::error::TryRecvError::Empty) => {}
                Err(tokio::sync::mpsc::error::TryRecvError::Disconnected) => {
                    // Poller died unexpectedly.
                    app.auth_error = Some("Auth process terminated unexpectedly".into());
                }
            }

            match event_handler.next()? {
                Event::Key(key) if key.kind == KeyEventKind::Press => {
                    let action = resolve(key, &app.mode);
                    if action == Action::Quit {
                        app.running = false;
                    }
                }
                _ => {}
            }
        }
    }

    Ok(())
}

/// After authentication succeeds, set up the Graph client, load data,
/// start webhooks, and run the normal event loop.
async fn post_auth_startup(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    app: &mut App,
    client: Arc<GraphClient>,
    config: &Config,
) -> anyhow::Result<()> {
    app.mode = AppMode::Normal;
    app.graph_client = Some(client.clone());
    app.connected = true;

    // Clear auth state.
    app.auth_user_code = None;
    app.auth_verification_uri = None;
    app.auth_error = None;

    // Start webhook infrastructure.
    app.startup_status = Some("Starting webhook server...".into());
    let _ = terminal.draw(|frame| ui::render(frame, app));

    let webhook_port = config.webhook_port;

    // The tunnel handshake and the Graph fetches are independent, so overlap
    // them: startup costs max(tunnel, workspace) rather than their sum.
    app.startup_status = Some("Starting tunnel and loading teams...".into());
    let _ = terminal.draw(|frame| ui::render(frame, app));

    let enable_tunnel = config.enable_tunnel;
    let (tunnel_result, workspace_result) = tokio::join!(
        async {
            if enable_tunnel {
                CloudflareTunnel::start(webhook_port).await.map(Some)
            } else {
                Ok(None)
            }
        },
        load_workspace(&client),
    );

    let tunnel = tunnel_result?;

    let base_url = tunnel
        .as_ref()
        .map(|t| t.public_url().to_string())
        .unwrap_or_else(|| format!("http://localhost:{webhook_port}"));

    let (sub_manager, event_rx, mut lifecycle_rx) = SubscriptionManager::new(base_url);
    let sub_manager = Arc::new(sub_manager);

    trams_api::webhook::start_webhook_server(webhook_port, sub_manager.clone()).await?;

    match workspace_result {
        Ok(workspace) => app.populate_workspace(workspace),
        Err(e) => {
            app.status_message = Some(format!("Failed to load data: {e}"));
            error!("Failed to load initial data: {e}");
        }
    }

    app.startup_status = None;

    // Subscribe to user-level chat notifications.
    {
        let sub_mgr = sub_manager.clone();
        let sub_client = client.clone();
        tokio::spawn(async move {
            if let Err(e) = sub_mgr
                .subscribe(&sub_client, SubscriptionTarget::UserChats)
                .await
            {
                info!("Failed to subscribe to user chats: {e}");
            }
        });
    }

    // Spawn background tasks.
    let sub_manager_bg = sub_manager.clone();
    let client_bg = client.clone();
    tokio::spawn(async move {
        subscription_renewal_loop(sub_manager_bg, client_bg).await;
    });

    // Spawn notification handler.
    let (notify_tx, mut notify_rx) = tokio::sync::mpsc::channel::<ChangeNotification>(64);
    spawn_notification_forwarder(event_rx, notify_tx);

    // Image fetch channel for async image loading.
    let (img_tx, mut img_rx) = tokio::sync::mpsc::channel::<(String, Option<Vec<u8>>)>(64);

    // Main event loop.
    let event_handler = EventHandler::new(Duration::from_millis(100));

    // The header's "Ns ago" is the only thing that moves without a state change,
    // so an idle screen still refreshes once a second.
    const IDLE_REFRESH: Duration = Duration::from_secs(1);
    let mut last_draw = Instant::now();

    while app.running {
        if app.dirty || last_draw.elapsed() >= IDLE_REFRESH {
            terminal.draw(|frame| ui::render(frame, app))?;
            app.dirty = false;
            last_draw = Instant::now();
        }

        // Load more messages when scrolled to the oldest loaded message.
        if app.at_oldest_message && app.messages_next_link.is_some() && !app.loading_more {
            load_more_messages(app, &client, terminal, &img_tx).await;
            app.dirty = true;
        }

        // Check for webhook notifications (non-blocking). Graph delivers these in
        // bursts, so do the per-notification bookkeeping for all of them but refetch
        // the active conversation at most once.
        let mut reload_active = false;
        let mut changed_paths: Vec<String> = Vec::new();
        while let Ok(notification) = notify_rx.try_recv() {
            match handle_webhook_notification(app, &sub_manager, &notification).await {
                ActiveUpdate::Nothing => {}
                ActiveUpdate::Message(path) => changed_paths.push(path),
                ActiveUpdate::Reload => reload_active = true,
            }
        }
        // Fetch just the messages that changed; fall back to the whole page only
        // when one cannot be placed, so paged-in history is preserved.
        let spliced = !changed_paths.is_empty();
        if !reload_active {
            for path in &changed_paths {
                if !splice_message(app, &client, path).await {
                    reload_active = true;
                    break;
                }
            }
        }
        if reload_active {
            reload_active_messages(app, &client).await;
        }
        if reload_active || spliced {
            queue_image_fetches(app, &img_tx);
            app.dirty = true;
        }

        // Handle lifecycle events (non-blocking).
        while let Ok(event) = lifecycle_rx.try_recv() {
            handle_lifecycle_event(&client, &sub_manager, event).await;
            app.dirty = true;
        }

        // Drain completed image fetches (non-blocking).
        while let Ok((url, maybe_bytes)) = img_rx.try_recv() {
            app.dirty = true;
            match maybe_bytes {
                Some(bytes) => {
                    if let Some(picker) = &app.image_picker {
                        if let Ok(dyn_img) = image::load_from_memory(&bytes) {
                            let (w, h) = (dyn_img.width(), dyn_img.height());
                            let protocol = Box::new(picker.new_resize_protocol(dyn_img));
                            app.image_cache.insert(
                                url,
                                CachedImage::Ready {
                                    protocol,
                                    img_width: w,
                                    img_height: h,
                                },
                            );
                        } else {
                            app.image_cache.insert(url, CachedImage::Failed);
                        }
                    }
                }
                None => {
                    app.image_cache.insert(url, CachedImage::Failed);
                }
            }
        }

        match event_handler.next()? {
            Event::Key(key) if key.kind == KeyEventKind::Press => {
                app.dirty = true;
                let action = resolve(key, &app.mode);
                handle_action(app, &client, &sub_manager, terminal, &img_tx, action).await;
            }
            Event::Mouse(mouse) => {
                app.dirty = true;
                handle_mouse(app, &client, &sub_manager, terminal, &img_tx, mouse).await;
            }
            Event::Resize(_, _) => app.dirty = true, // ratatui handles resize
            _ => {}
        }
    }

    // Show shutdown overlay while cleaning up.
    app.shutting_down = true;
    let _ = terminal.draw(|frame| ui::render(frame, app));

    // Save read state for the current conversation before exiting.
    if let Some(id) = app.active.id().map(str::to_string) {
        app.update_last_read(&id);
    }
    app.save_read_state();

    // Cleanup.
    info!("Shutting down...");
    sub_manager.unsubscribe_all(&client).await;

    Ok(())
}

/// Fetch the signed-in user, their teams with channels, and their chats.
///
/// Everything that can overlap does: the three top-level calls run together, and
/// the per-team channel fetches fan out across a `JoinSet`.
async fn load_workspace(client: &Arc<GraphClient>) -> trams_api::Result<trams_tui::app::Workspace> {
    let (user_result, teams_result, chats_result) =
        tokio::join!(client.me(), client.list_joined_teams(), client.list_chats());

    let user = user_result?;
    let teams = teams_result?;
    let chats = chats_result.unwrap_or_default();

    let mut channel_tasks = tokio::task::JoinSet::new();
    for (i, team) in teams.iter().enumerate() {
        let team_id = team.id.clone();
        let client = client.clone();
        channel_tasks
            .spawn(async move { (i, client.list_channels(&team_id).await.unwrap_or_default()) });
    }

    let mut team_channels: Vec<(usize, Vec<Channel>)> = Vec::new();
    while let Some(Ok(result)) = channel_tasks.join_next().await {
        team_channels.push(result);
    }
    team_channels.sort_by_key(|(i, _)| *i);

    let teams = teams
        .into_iter()
        .zip(team_channels)
        .map(|(team, (_, channels))| (team, channels))
        .collect();

    Ok((user, teams, chats))
}

/// Hand a URL or file to the platform's default application.
fn open_external(url: &str) -> io::Result<std::process::Child> {
    if cfg!(target_os = "macos") {
        std::process::Command::new("open").arg(url).spawn()
    } else if cfg!(target_os = "windows") {
        std::process::Command::new("cmd")
            .args(["/C", "start", url])
            .spawn()
    } else {
        std::process::Command::new("xdg-open").arg(url).spawn()
    }
}

/// Move a list cursor one step, clamped to `len`.
fn step(index: &mut usize, len: usize, up: bool) {
    if up {
        *index = index.saturating_sub(1);
    } else if *index + 1 < len {
        *index += 1;
    }
}

async fn handle_action(
    app: &mut App,
    client: &GraphClient,
    sub_manager: &Arc<SubscriptionManager>,
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    img_tx: &tokio::sync::mpsc::Sender<(String, Option<Vec<u8>>)>,
    action: Action,
) {
    use Action::*;
    match action {
        Quit | ToggleFocus | Up | Down | ToggleCollapse | NextChannel | PrevChannel
        | MessageSelectMode | PageUp | PageDown => {
            handle_navigation(app, client, sub_manager, terminal, img_tx, action).await
        }
        InsertChar(_) | Backspace | Delete | CursorLeft | CursorRight | Home | End | WordLeft
        | WordRight | HistoryPrev | HistoryNext => handle_editing(app, action),
        Reply | React | EditMessage | DeleteMessage | YankMessage | OpenUrl | OpenAttachment => {
            handle_message_action(app, client, sub_manager, action).await
        }
        Select | Back | ChannelSwitcher | SetPresence | Help | Debug => {
            handle_overlay_action(app, client, sub_manager, terminal, img_tx, action).await
        }
        SendMessage => handle_send(app, client, action).await,
        None => {}
    }
}

/// Cursor movement, focus, scrolling and conversation switching.
async fn handle_navigation(
    app: &mut App,
    client: &GraphClient,
    sub_manager: &Arc<SubscriptionManager>,
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    img_tx: &tokio::sync::mpsc::Sender<(String, Option<Vec<u8>>)>,
    action: Action,
) {
    match action {
        Action::Quit => app.running = false,
        Action::ToggleFocus => {
            app.focus = match app.focus {
                Focus::Sidebar => Focus::Messages,
                Focus::Messages => Focus::Sidebar,
            };
        }
        Action::Up | Action::Down => {
            let up = action == Action::Up;

            // Overlays with a selectable list all just move a cursor.
            let cursor = match app.mode {
                AppMode::PresencePicker => Some((&mut app.presence_index, PRESENCE_TYPES.len())),
                AppMode::Debug => Some((&mut app.debug_sub_index, app.debug_subs.len())),
                AppMode::ChannelSwitcher => {
                    Some((&mut app.switcher_index, app.switcher_results.len()))
                }
                _ => None,
            };
            if let Some((index, len)) = cursor {
                step(index, len, up);
                return;
            }

            match app.focus {
                Focus::Sidebar => {
                    if up {
                        app.sidebar_up()
                    } else {
                        app.sidebar_down()
                    }
                }
                Focus::Messages => {
                    let newest_bottom = app.newest_bottom;
                    let len = app.messages.len();
                    match app.selected_message.as_mut() {
                        // Messages are newest-first, so visually up is a higher
                        // index whenever the newest message sits at the bottom.
                        Some(sel) => step(sel, len, up != newest_bottom),
                        None if up => app.scroll_up(1),
                        None => app.scroll_down(1),
                    }
                }
            }
        }
        Action::ToggleCollapse => {
            if app.mode == AppMode::MessageSelect {
                if let Some(idx) = app.selected_message {
                    app.toggle_thread_collapse(idx);
                }
            } else {
                app.toggle_collapse();
            }
        }
        Action::NextChannel => {
            app.sidebar_down();
            if let Some(conversation) = app.select_sidebar_item() {
                switch_conversation(app, client, sub_manager, terminal, img_tx, conversation).await;
            }
        }
        Action::PrevChannel => {
            app.sidebar_up();
            if let Some(conversation) = app.select_sidebar_item() {
                switch_conversation(app, client, sub_manager, terminal, img_tx, conversation).await;
            }
        }
        Action::MessageSelectMode => {
            if !app.messages.is_empty() {
                app.mode = AppMode::MessageSelect;
                app.selected_message = if app.newest_bottom {
                    Some(0) // index 0 = newest message, shown at bottom
                } else {
                    Some(app.messages.len().saturating_sub(1))
                };
            }
        }
        Action::PageUp => {
            app.scroll_up(10);
        }
        Action::PageDown => {
            app.scroll_down(10);
        }
        _ => {}
    }
}

/// Edits to the compose buffer: text, cursor motion and history.
fn handle_editing(app: &mut App, action: Action) {
    match action {
        Action::InsertChar(c) => {
            if app.mode == AppMode::ChannelSwitcher {
                app.switcher_query.push(c);
                app.update_switcher_results();
            } else {
                app.input_insert(c);
            }
        }
        Action::Backspace => {
            if app.mode == AppMode::ChannelSwitcher {
                app.switcher_query.pop();
                app.update_switcher_results();
            } else {
                app.input_backspace();
            }
        }
        Action::Delete => app.input_delete(),
        Action::CursorLeft => {
            if app.mode == AppMode::ReactionPicker {
                if app.reaction_index > 0 {
                    app.reaction_index -= 1;
                }
            } else {
                app.input_left();
            }
        }
        Action::CursorRight => {
            if app.mode == AppMode::ReactionPicker {
                if app.reaction_index + 1 < REACTION_TYPES.len() {
                    app.reaction_index += 1;
                }
            } else {
                app.input_right();
            }
        }
        Action::Home => app.input_cursor = 0,
        Action::End => app.input_cursor = app.input_buffer.len(),
        Action::WordLeft => app.input_word_left(),
        Action::WordRight => app.input_word_right(),
        Action::HistoryPrev => app.history_prev(),
        Action::HistoryNext => app.history_next(),
        _ => {}
    }
}

/// Actions on the selected message: reply, react, edit, delete, yank, open.
async fn handle_message_action(
    app: &mut App,
    client: &GraphClient,
    sub_manager: &Arc<SubscriptionManager>,
    action: Action,
) {
    match action {
        Action::Reply => {
            if app.mode == AppMode::MessageSelect {
                if let ActiveConversation::Channel {
                    ref team_id,
                    ref channel_id,
                } = app.active
                {
                    if let Some(idx) = app.selected_message {
                        if let Some(parent_id) = app.resolve_parent_message_id(idx) {
                            app.reply_context = Some(ReplyContext {
                                team_id: team_id.clone(),
                                channel_id: channel_id.clone(),
                                message_id: parent_id,
                            });
                            app.mode = AppMode::Input;
                        }
                    }
                }
            }
        }
        Action::React => {
            if app.mode == AppMode::MessageSelect && app.selected_message.is_some() {
                app.reaction_index = 0;
                app.mode = AppMode::ReactionPicker;
            }
        }
        Action::EditMessage => {
            if app.mode == AppMode::MessageSelect {
                if let Some(idx) = app.selected_message {
                    if app.is_own_message(&app.messages[idx]) {
                        if let Some(resource_path) = app.message_resource_path(idx) {
                            let content = app.displayed_text(idx).unwrap_or_default().to_string();
                            app.edit_context = Some(EditContext { resource_path });
                            app.input_buffer = content;
                            app.input_cursor = app.input_buffer.len();
                            app.mode = AppMode::Input;
                        }
                    } else {
                        app.status_message = Some("Can only edit your own messages".into());
                    }
                }
            }
        }
        Action::DeleteMessage => {
            if app.mode == AppMode::Debug {
                if let Some(sub) = app.debug_subs.get(app.debug_sub_index) {
                    let sub_id = sub.0.clone();
                    sub_manager.unsubscribe_one(client, &sub_id).await;
                    app.debug_subs.remove(app.debug_sub_index);
                    if app.debug_sub_index >= app.debug_subs.len() && app.debug_sub_index > 0 {
                        app.debug_sub_index -= 1;
                    }
                    app.status_message = Some("Subscription removed".into());
                }
            } else if app.mode == AppMode::MessageSelect {
                if let Some(idx) = app.selected_message {
                    if app.is_own_message(&app.messages[idx]) {
                        if let Some(resource_path) = app.message_resource_path(idx) {
                            match client.delete_message(&resource_path).await {
                                Ok(()) => {
                                    app.remove_message(idx);
                                    app.status_message = Some("Message deleted".into());
                                    if app.messages.is_empty() {
                                        app.selected_message = None;
                                        app.mode = AppMode::Normal;
                                    } else {
                                        let new_idx = idx.min(app.messages.len() - 1);
                                        app.selected_message = Some(new_idx);
                                    }
                                }
                                Err(e) => {
                                    app.status_message = Some(format!("Delete failed: {e}"));
                                }
                            }
                        }
                    } else {
                        app.status_message = Some("Can only delete your own messages".into());
                    }
                }
            }
        }
        Action::YankMessage => {
            if app.mode == AppMode::MessageSelect {
                if let Some(idx) = app.selected_message {
                    if let Some(content) = app.displayed_text(idx) {
                        // Use OSC 52 escape sequence to copy to system clipboard.
                        // This works in most modern terminals (kitty, alacritty, iTerm2, etc.)
                        use base64::Engine;
                        let encoded =
                            base64::engine::general_purpose::STANDARD.encode(content.as_bytes());
                        let _ = crossterm::execute!(
                            io::stdout(),
                            crossterm::style::Print(format!("\x1b]52;c;{encoded}\x07"))
                        );
                        app.status_message = Some("Copied to clipboard".into());
                    }
                }
            }
        }
        Action::OpenUrl => {
            if app.mode == AppMode::MessageSelect {
                if let Some(idx) = app.selected_message {
                    if let Some(content) = app.message_text(idx) {
                        let urls = extract_urls(&content);
                        if urls.is_empty() {
                            app.status_message = Some("No URLs found in message".into());
                        } else {
                            // Open the first URL found.
                            let url = &urls[0];
                            let result = open_external(url);
                            match result {
                                Ok(_) => {
                                    let msg = if urls.len() > 1 {
                                        format!("Opened URL (1 of {})", urls.len())
                                    } else {
                                        "Opened URL".into()
                                    };
                                    app.status_message = Some(msg);
                                }
                                Err(e) => {
                                    app.status_message = Some(format!("Failed to open URL: {e}"));
                                }
                            }
                        }
                    }
                }
            }
        }
        Action::OpenAttachment => {
            if app.mode == AppMode::MessageSelect {
                if let Some(idx) = app.selected_message {
                    let msg = &app.messages[idx];
                    let att = msg.attachments.iter().find_map(|a| a.content_url.as_ref());
                    if let Some(url) = att {
                        let result = open_external(url);
                        match result {
                            Ok(_) => app.status_message = Some("Opening attachment...".into()),
                            Err(e) => app.status_message = Some(format!("Failed to open: {e}")),
                        }
                    } else {
                        app.status_message = Some("No attachments on this message".into());
                    }
                }
            }
        }
        _ => {}
    }
}

/// Opening, closing and confirming the overlay modes.
async fn handle_overlay_action(
    app: &mut App,
    client: &GraphClient,
    sub_manager: &Arc<SubscriptionManager>,
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    img_tx: &tokio::sync::mpsc::Sender<(String, Option<Vec<u8>>)>,
    action: Action,
) {
    match action {
        Action::Select => {
            if app.mode == AppMode::PresencePicker {
                let (label, availability, activity) = PRESENCE_TYPES[app.presence_index];
                if availability.is_empty() {
                    // "Reset" option — clear preferred presence.
                    match client.clear_presence().await {
                        Ok(()) => {
                            app.current_presence = None;
                            app.status_message = Some("Presence reset to automatic".into());
                        }
                        Err(e) => {
                            app.status_message = Some(format!("Failed to reset presence: {e}"));
                        }
                    }
                } else {
                    match client.set_presence(availability, activity).await {
                        Ok(()) => {
                            app.current_presence = Some(availability.to_string());
                            app.status_message = Some(format!("Status set to {label}"));
                        }
                        Err(e) => {
                            app.status_message = Some(format!("Failed to set presence: {e}"));
                        }
                    }
                }
                app.close_overlay();
            } else if app.mode == AppMode::ReactionPicker {
                if let Some(msg_idx) = app.selected_message {
                    let (emoji, _) = REACTION_TYPES[app.reaction_index];
                    if let Some(resource_path) = app.message_resource_path(msg_idx) {
                        if let Err(e) = client.set_reaction(&resource_path, emoji).await {
                            app.status_message = Some(format!("Reaction failed: {e}"));
                        }
                    }
                    app.mode = AppMode::MessageSelect;
                }
            } else if app.mode == AppMode::ChannelSwitcher {
                if let Some(conversation) = app.select_switcher_item() {
                    app.mode = AppMode::Normal;
                    switch_conversation(app, client, sub_manager, terminal, img_tx, conversation)
                        .await;
                }
            } else if app.focus == Focus::Sidebar {
                if let Some(conversation) = app.select_sidebar_item() {
                    switch_conversation(app, client, sub_manager, terminal, img_tx, conversation)
                        .await;
                }
            }
        }
        Action::Back => match app.mode {
            AppMode::Input => {
                app.mode = AppMode::Normal;
                app.reply_context = None;
                app.edit_context = None;
                app.input_buffer.clear();
                app.input_cursor = 0;
            }
            AppMode::ChannelSwitcher => app.mode = AppMode::Normal,
            AppMode::MessageSelect => {
                app.mode = AppMode::Normal;
                app.selected_message = None;
            }
            AppMode::ReactionPicker => {
                app.mode = AppMode::MessageSelect;
            }
            AppMode::PresencePicker => {
                app.close_overlay();
            }
            AppMode::Help | AppMode::Debug => {
                app.close_overlay();
            }
            AppMode::Normal | AppMode::Setup | AppMode::Authenticating => {}
        },
        Action::ChannelSwitcher => {
            app.mode = AppMode::ChannelSwitcher;
            app.reset_switcher();
            app.update_switcher_results();
        }
        Action::SetPresence => {
            if app.mode == AppMode::PresencePicker {
                app.close_overlay();
            } else {
                // Fetch current presence before showing the picker.
                if let Ok(presence) = client.get_presence().await {
                    app.current_presence = presence.availability;
                }
                app.presence_index = 0;
                app.open_overlay(AppMode::PresencePicker);
            }
        }
        Action::Help => {
            if app.mode == AppMode::Help {
                app.close_overlay();
            } else {
                app.open_overlay(AppMode::Help);
            }
        }
        Action::Debug => {
            if app.mode == AppMode::Debug {
                app.close_overlay();
            } else {
                // Subscriptions are stored separately for interactive management.
                app.debug_subs = sub_manager.list_active_detailed().await;
                app.debug_sub_index = 0;
                app.debug_lines = debug_lines(app);
                app.open_overlay(AppMode::Debug);
            }
        }
        _ => {}
    }
}

/// Sending the composed message, as a new post, reply or edit.
async fn handle_send(app: &mut App, client: &GraphClient, action: Action) {
    if action != Action::SendMessage {
        return;
    }
    if app.mode == AppMode::Normal {
        app.mode = AppMode::Input;
        return;
    }
    if app.mode == AppMode::Input {
        let raw_text = app.take_input();
        let text = format_message(&raw_text);
        if !text.is_empty() {
            if let Some(ctx) = app.edit_context.take() {
                match client.edit_message(&ctx.resource_path, &text).await {
                    Ok(_) => {
                        app.status_message = Some("Message edited".into());
                    }
                    Err(e) => app.status_message = Some(format!("Edit failed: {e}")),
                }
            } else if let Some(ctx) = app.reply_context.take() {
                match client
                    .send_channel_reply(&ctx.team_id, &ctx.channel_id, &ctx.message_id, &text)
                    .await
                {
                    Ok(_) => app.total_messages_sent += 1,
                    Err(e) => app.status_message = Some(format!("Reply failed: {e}")),
                }
            } else {
                match send_message(app, client, &text).await {
                    Ok(_) => app.total_messages_sent += 1,
                    Err(e) => app.status_message = Some(format!("Send failed: {e}")),
                }
            }
        } else {
            app.reply_context = None;
            app.edit_context = None;
        }
        app.mode = AppMode::Normal;
    }
}

/// Build the text shown in the debug overlay.
///
/// Pure formatting over the current state, kept out of the key dispatcher.
fn debug_lines(app: &App) -> Vec<String> {
    // Populate debug info.
    let mut lines = Vec::new();

    // User info.
    if let Some(ref user) = app.user {
        lines.push(format!(
            "User: {}",
            user.display_name.as_deref().unwrap_or("?")
        ));
        lines.push(format!(
            "  {}",
            user.user_principal_name.as_deref().unwrap_or("?")
        ));
    }

    lines.push(String::new());

    // Active conversation.
    lines.push(format!("Active: {}", app.active_name()));
    match &app.active {
        ActiveConversation::Channel {
            team_id,
            channel_id,
        } => {
            lines.push(format!("  team:    {team_id}"));
            lines.push(format!("  channel: {channel_id}"));
        }
        ActiveConversation::Chat { chat_id } => {
            lines.push(format!("  chat: {chat_id}"));
        }
        ActiveConversation::None => {}
    }
    lines.push(format!(
        "  Mode: {:?}  Focus: {:?}",
        app.previous_mode.as_ref().unwrap_or(&app.mode),
        app.focus
    ));

    lines.push(String::new());

    // Message state.
    lines.push(format!(
        "Messages: {}  Scroll: {}",
        app.messages.len(),
        app.message_scroll
    ));
    if let Some(sel) = app.selected_message {
        lines.push(format!("  Selected: {sel}"));
    }
    if app.messages_next_link.is_some() {
        lines.push("  More messages available (paginated)".into());
    }

    lines.push(String::new());

    // Stats.
    lines.push("Stats:".into());
    lines.push(format!("  Events received: {}", app.event_count));
    lines.push(format!("  Messages sent: {}", app.total_messages_sent));
    if let Some(t) = app.last_event_time {
        let ago = (chrono::Utc::now() - t).num_seconds();
        lines.push(format!("  Last event: {ago}s ago"));
    }

    lines.push(String::new());

    // Data counts.
    lines.push(format!("Teams: {}", app.teams.len()));
    let total_channels: usize = app.teams.iter().map(|t| t.channels.len()).sum();
    lines.push(format!("  Channels: {total_channels}"));
    lines.push(format!("Chats: {}", app.chats.len()));
    let total_unread: usize = app.unread.values().sum();
    lines.push(format!(
        "Unread: {} conversations ({total_unread} total)",
        app.unread.len()
    ));
    lines.push(format!("Image cache: {} entries", app.image_cache.len()));

    lines
}

async fn switch_conversation(
    app: &mut App,
    client: &GraphClient,
    sub_manager: &Arc<SubscriptionManager>,
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    img_tx: &tokio::sync::mpsc::Sender<(String, Option<Vec<u8>>)>,
    conversation: ActiveConversation,
) {
    // Save read state for the conversation we're leaving.
    if let Some(id) = app.active.id().map(str::to_string) {
        app.update_last_read(&id);
    }

    // Clear unread for the conversation we're switching to.
    if let Some(id) = conversation.id().map(str::to_string) {
        app.clear_unread(&id);
    }

    app.active = conversation;
    app.clear_messages();
    app.message_scroll = 0;
    app.selected_message = None;
    app.messages_next_link = None;
    app.loading_more = false;
    app.at_oldest_message = false;
    app.loading = true;

    // Draw immediately to show "Loading..." before the async fetch.
    let _ = terminal.draw(|frame| ui::render(frame, app));

    // The two conversation kinds differ only in which endpoint they load from.
    let loaded = match &app.active {
        ActiveConversation::Channel {
            team_id,
            channel_id,
        } => Some((
            "channel",
            client.list_channel_messages(team_id, channel_id).await,
        )),
        ActiveConversation::Chat { chat_id } => {
            Some(("chat", client.list_chat_messages(chat_id).await))
        }
        ActiveConversation::None => None,
    };

    if let Some((kind, result)) = loaded {
        match result {
            Ok((msgs, next_link)) => {
                let with_reactions = msgs.iter().filter(|m| !m.reactions.is_empty()).count();
                debug!(
                    "Loaded {} {kind} messages, {with_reactions} with reactions",
                    msgs.len()
                );
                app.set_messages(msgs);
                app.messages_next_link = next_link;
            }
            Err(e) => {
                app.status_message = Some(format!("Failed to load messages: {e}"));
            }
        }

        // Subscribe in background — don't block the UI.
        if let Some(target) = app.active.subscription_target() {
            let sub_client = app.graph_client.as_ref().unwrap().clone();
            let sub_mgr = Arc::clone(sub_manager);
            tokio::spawn(async move {
                if let Err(e) = sub_mgr.subscribe(&sub_client, target).await {
                    info!("Failed to subscribe to {kind} messages: {e}");
                }
            });
        }
    }

    app.loading = false;

    // Queue image fetches for any images in the loaded messages.
    queue_image_fetches(app, img_tx);
}

/// Load the next page of older messages for the active conversation.
async fn load_more_messages(
    app: &mut App,
    client: &GraphClient,
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    img_tx: &tokio::sync::mpsc::Sender<(String, Option<Vec<u8>>)>,
) {
    let next_link = match app.messages_next_link.take() {
        Some(link) => link,
        None => return,
    };

    app.loading_more = true;
    app.at_oldest_message = false;
    let _ = terminal.draw(|frame| ui::render(frame, app));

    let result = client.load_more_messages(&next_link).await;

    match result {
        Ok((msgs, new_next_link)) => {
            debug!("Loaded {} older messages", msgs.len());
            app.extend_messages(msgs);
            app.messages_next_link = new_next_link;
        }
        Err(e) => {
            app.status_message = Some(format!("Failed to load older messages: {e}"));
            // Restore the link so the user can retry.
            app.messages_next_link = Some(next_link);
        }
    }

    app.loading_more = false;
    queue_image_fetches(app, img_tx);
}

async fn send_message(app: &App, client: &GraphClient, content: &str) -> trams_api::Result<()> {
    match &app.active {
        ActiveConversation::Channel {
            team_id,
            channel_id,
        } => {
            client
                .send_channel_message(team_id, channel_id, content)
                .await?;
        }
        ActiveConversation::Chat { chat_id } => {
            client.send_chat_message(chat_id, content).await?;
        }
        ActiveConversation::None => {}
    }
    Ok(())
}

async fn handle_mouse(
    app: &mut App,
    client: &GraphClient,
    sub_manager: &Arc<SubscriptionManager>,
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    img_tx: &tokio::sync::mpsc::Sender<(String, Option<Vec<u8>>)>,
    mouse: MouseEvent,
) {
    let pos = Position::new(mouse.column, mouse.row);
    let row = mouse.row;

    match mouse.kind {
        MouseEventKind::Down(MouseButton::Left) => {
            // Click in sidebar area.
            if app.area_sidebar.contains(pos) {
                app.focus = Focus::Sidebar;
                // Compute clicked item index (offset by 1 for border).
                let clicked_row = (row - app.area_sidebar.y).saturating_sub(1) as usize;
                if clicked_row < app.sidebar_items.len() {
                    app.sidebar_index = clicked_row;
                    if let Some(conversation) = app.select_sidebar_item() {
                        switch_conversation(
                            app,
                            client,
                            sub_manager,
                            terminal,
                            img_tx,
                            conversation,
                        )
                        .await;
                    }
                }
            }
            // Click in messages area.
            else if app.area_messages.contains(pos) {
                app.focus = Focus::Messages;
                // Resolve the click against the row map the renderer published,
                // so it lands on the message actually drawn under the cursor.
                let clicked_row = (row - app.area_messages.y).saturating_sub(1) as usize;
                if let Some(orig_idx) = app.message_rows.get(clicked_row).copied().flatten() {
                    app.selected_message = Some(orig_idx);
                    app.mode = AppMode::MessageSelect;
                }
            }
            // Click in input area.
            else if app.area_input.contains(pos) && app.mode != AppMode::Input {
                app.mode = AppMode::Input;
            }
        }
        MouseEventKind::ScrollUp | MouseEventKind::ScrollDown => {
            let up = mouse.kind == MouseEventKind::ScrollUp;

            if app.area_messages.contains(pos) {
                if up {
                    app.scroll_up(3)
                } else {
                    app.scroll_down(3)
                }
            } else if app.area_sidebar.contains(pos) {
                if up {
                    app.sidebar_up()
                } else {
                    app.sidebar_down()
                }
            }
        }
        _ => {}
    }
}

/// Record one webhook notification. Returns true when it affects the conversation
/// currently on screen, meaning its messages need refetching.
/// What a change notification means for the conversation currently on screen.
enum ActiveUpdate {
    /// Nothing to do for the visible conversation.
    Nothing,
    /// One message changed; fetch just it from this Graph path.
    Message(String),
    /// Refetch the whole conversation — we could not identify a single message.
    Reload,
}

async fn handle_webhook_notification(
    app: &mut App,
    sub_manager: &SubscriptionManager,
    notification: &ChangeNotification,
) -> ActiveUpdate {
    // Track stats.
    app.last_event_time = Some(chrono::Utc::now());
    app.event_count += 1;

    // Resolve which conversation this notification is for.
    if let Some(ref sub_id) = notification.subscription_id {
        if let Some(target) = sub_manager.resolve_target(sub_id).await {
            let resolved = match &target {
                SubscriptionTarget::ChannelMessages { channel_id, .. } => {
                    let active = matches!(
                        &app.active,
                        ActiveConversation::Channel { channel_id: active_ch, .. }
                        if active_ch == channel_id
                    );
                    Some((channel_id.clone(), active))
                }
                SubscriptionTarget::ChatMessages { chat_id } => {
                    let active = matches!(
                        &app.active,
                        ActiveConversation::Chat { chat_id: active_ch }
                        if active_ch == chat_id
                    );
                    Some((chat_id.clone(), active))
                }
                SubscriptionTarget::UserChats => {
                    // Extract the chat_id from the notification's resourceData.
                    notification.resource_data.as_ref().and_then(|rd| {
                        rd.id.as_ref().map(|chat_id| {
                            let active = matches!(
                                &app.active,
                                ActiveConversation::Chat { chat_id: active_ch }
                                if active_ch == chat_id
                            );
                            (chat_id.clone(), active)
                        })
                    })
                }
            };

            if let Some((notif_id, is_active)) = resolved {
                if !is_active {
                    app.mark_unread(&notif_id);

                    // Fire a desktop notification for background messages.
                    let conv_name = app
                        .conversation_name(&notif_id)
                        .unwrap_or_else(|| "New message".into());
                    send_desktop_notification(conv_name);

                    return ActiveUpdate::Nothing;
                }
            }
        }
    }

    // A deletion cannot be fetched, and a notification without a resource does
    // not say what changed; both need the full page.
    match notification.resource_path() {
        Some(path) if !notification.is_deleted() => ActiveUpdate::Message(path),
        _ => ActiveUpdate::Reload,
    }
}

/// Fetch the single message a notification points at and splice it in.
///
/// Returns `false` if the fetch fails or the message cannot be placed, so the
/// caller falls back to refetching the whole conversation.
async fn splice_message(app: &mut App, client: &GraphClient, path: &str) -> bool {
    match client.get::<trams_api::models::Message>(path).await {
        Ok(msg) => {
            if !app.upsert_message(msg) {
                return false;
            }
            // Keep the chat's sidebar recency in step, as a full reload did.
            if let ActiveConversation::Chat { chat_id } = &app.active {
                let chat_id = chat_id.clone();
                app.bump_chat(&chat_id);
            }
            true
        }
        Err(e) => {
            debug!("Splice of {path} failed, falling back to reload: {e}");
            false
        }
    }
}

/// Refetch the active conversation's messages in place.
async fn reload_active_messages(app: &mut App, client: &GraphClient) {
    match &app.active {
        ActiveConversation::Channel {
            team_id,
            channel_id,
        } => {
            if let Ok((msgs, next_link)) = client.list_channel_messages(team_id, channel_id).await {
                app.set_messages(msgs);
                app.messages_next_link = next_link;
            }
        }
        ActiveConversation::Chat { chat_id } => {
            let chat_id = chat_id.clone();
            if let Ok((msgs, next_link)) = client.list_chat_messages(&chat_id).await {
                app.set_messages(msgs);
                app.messages_next_link = next_link;
            }
            app.bump_chat(&chat_id);
        }
        ActiveConversation::None => {}
    }
}

async fn handle_lifecycle_event(
    client: &GraphClient,
    sub_manager: &Arc<SubscriptionManager>,
    event: LifecycleEvent,
) {
    match event {
        LifecycleEvent::SubscriptionRemoved { subscription_id }
        | LifecycleEvent::ReauthorizationRequired { subscription_id } => {
            info!("Re-subscribing after lifecycle event for {subscription_id}");
            if let Err(e) = sub_manager.resubscribe(client, &subscription_id).await {
                error!("Failed to re-subscribe: {e}");
            }
        }
        LifecycleEvent::Missed { subscription_id } => {
            info!("Missed notifications for subscription {subscription_id}");
            // The next regular notification will trigger a message reload,
            // so we just log this for now.
        }
    }
}

fn spawn_notification_forwarder(
    mut rx: broadcast::Receiver<ChangeNotification>,
    tx: tokio::sync::mpsc::Sender<ChangeNotification>,
) {
    tokio::spawn(async move {
        loop {
            match rx.recv().await {
                Ok(notification) => {
                    let _ = tx.send(notification).await;
                }
                Err(broadcast::error::RecvError::Lagged(n)) => {
                    info!("Notification forwarder lagged by {n} messages");
                }
                Err(broadcast::error::RecvError::Closed) => break,
            }
        }
    });
}

/// Convert markdown-style formatting to HTML for Teams messages.
///
/// Supports: `*bold*`, `_italic_`, `` `code` ``, and ` ```block``` `.
fn format_message(input: &str) -> String {
    let mut result = String::with_capacity(input.len());

    // Handle code blocks first (```...```).
    let mut rest = input;
    while let Some(start) = rest.find("```") {
        result.push_str(&format_inline(&rest[..start]));
        let after_open = &rest[start + 3..];
        if let Some(end) = after_open.find("```") {
            result.push_str("<pre>");
            result.push_str(&after_open[..end]);
            result.push_str("</pre>");
            rest = &after_open[end + 3..];
        } else {
            // No closing ```, treat as literal.
            result.push_str("```");
            rest = after_open;
        }
    }
    result.push_str(&format_inline(rest));

    result
}

/// Apply inline formatting: `*bold*`, `_italic_`, `` `code` ``.
fn format_inline(input: &str) -> String {
    let mut result = String::with_capacity(input.len());
    let chars: Vec<char> = input.chars().collect();
    let mut i = 0;

    while i < chars.len() {
        // Inline code: `...`
        if chars[i] == '`' {
            if let Some(end) = chars[i + 1..].iter().position(|&c| c == '`') {
                result.push_str("<code>");
                result.extend(&chars[i + 1..i + 1 + end]);
                result.push_str("</code>");
                i += end + 2;
                continue;
            }
        }
        // Bold: *...*
        if chars[i] == '*' {
            if let Some(end) = chars[i + 1..].iter().position(|&c| c == '*') {
                if end > 0 {
                    result.push_str("<b>");
                    result.extend(&chars[i + 1..i + 1 + end]);
                    result.push_str("</b>");
                    i += end + 2;
                    continue;
                }
            }
        }
        // Italic: _..._
        if chars[i] == '_' {
            if let Some(end) = chars[i + 1..].iter().position(|&c| c == '_') {
                if end > 0 {
                    result.push_str("<i>");
                    result.extend(&chars[i + 1..i + 1 + end]);
                    result.push_str("</i>");
                    i += end + 2;
                    continue;
                }
            }
        }
        result.push(chars[i]);
        i += 1;
    }

    result
}

/// Extract URLs from HTML or plain text content.
fn extract_urls(content: &str) -> Vec<String> {
    let mut urls = Vec::new();

    // Extract href attributes from anchor tags.
    let mut search = content;
    while let Some(href_pos) = search.find("href=\"") {
        let val_start = href_pos + 6;
        if let Some(val_end) = search[val_start..].find('"') {
            let url = &search[val_start..val_start + val_end];
            if url.starts_with("http://") || url.starts_with("https://") {
                urls.push(url.to_string());
            }
            search = &search[val_start + val_end..];
        } else {
            break;
        }
    }

    // Extract src URLs from <img> and <video> tags.
    for src in html::img_srcs(content)
        .into_iter()
        .chain(html::video_srcs(content))
    {
        if !urls.contains(&src) {
            urls.push(src);
        }
    }

    // Also find bare URLs in the text.
    for word in content.split_whitespace() {
        let clean = html::strip_tags(word);
        if (clean.starts_with("http://") || clean.starts_with("https://")) && !urls.contains(&clean)
        {
            urls.push(clean);
        }
    }

    urls
}

/// Scan current messages for image URLs and spawn fetch tasks for any not yet cached.
fn queue_image_fetches(
    app: &mut App,
    img_tx: &tokio::sync::mpsc::Sender<(String, Option<Vec<u8>>)>,
) {
    if !app.enable_images {
        return;
    }
    let graph_client = match app.graph_client.as_ref() {
        Some(c) => c.clone(),
        None => return,
    };
    for msg in &app.messages {
        let body = msg
            .body
            .as_ref()
            .and_then(|b| b.content.as_deref())
            .unwrap_or("");
        for url in html::img_srcs(body) {
            if app.image_cache.contains_key(&url) {
                continue;
            }
            app.image_cache.insert(url.clone(), CachedImage::Loading);

            let tx = img_tx.clone();
            let fetch_url = url.clone();
            let client = graph_client.clone();
            tokio::spawn(async move {
                let result = client.get_bytes(&fetch_url).await.ok();
                let _ = tx.send((fetch_url, result)).await;
            });
        }
    }
}

/// Send a desktop notification for a background message.
///
/// `show()` is a blocking IPC round trip (D-Bus on Linux, `osascript` on
/// macOS), so it runs off the event loop: a burst of notifications must not
/// stall rendering or input.
fn send_desktop_notification(summary: String) {
    tokio::task::spawn_blocking(move || {
        let _ = notify_rust::Notification::new()
            .summary("Trams - Microsoft Teams")
            .body(&summary)
            .timeout(5000)
            .show();
    });
}

async fn subscription_renewal_loop(
    sub_manager: Arc<SubscriptionManager>,
    client: Arc<GraphClient>,
) {
    let mut interval = tokio::time::interval(Duration::from_secs(45 * 60)); // Renew every 45 min (chat subs expire at 55 min)
    interval.tick().await; // Skip immediate tick
    loop {
        interval.tick().await;
        if let Err(e) = sub_manager.renew_all(&client).await {
            error!("Subscription renewal failed: {e}");
        }
    }
}

/// Fetch messages from a channel or chat and dump debug info to stdout.
async fn dump_messages(config: &Config, target: &str) -> anyhow::Result<()> {
    let auth = Arc::new(AuthManager::new(&config.client_id, &config.tenant_id));
    if !auth.load_cached_token().await? {
        anyhow::bail!("No cached token. Run trams normally first to authenticate.");
    }
    let client = GraphClient::new(auth);

    let (messages, _next_link) = if let Some((team_id, channel_id)) = target.split_once(':') {
        println!("Fetching channel messages: team={team_id} channel={channel_id}");
        client.list_channel_messages(team_id, channel_id).await?
    } else {
        println!("Fetching chat messages: chat={target}");
        client.list_chat_messages(target).await?
    };

    println!("Got {} messages\n", messages.len());

    for (i, msg) in messages.iter().enumerate() {
        let sender = msg.sender_name().unwrap_or("?");
        let body = msg
            .body
            .as_ref()
            .and_then(|b| b.content.as_deref())
            .unwrap_or("")
            .chars()
            .take(80)
            .collect::<String>();
        let subject = msg
            .subject
            .as_deref()
            .unwrap_or("")
            .chars()
            .take(40)
            .collect::<String>();

        println!("[{i}] id={}", msg.id);
        println!("    sender: {sender}");
        if !subject.is_empty() {
            println!("    subject: {subject}");
        }
        println!("    body: {body}");
        println!(
            "    reactions ({}): {:?}",
            msg.reactions.len(),
            msg.reactions
        );
        println!();
    }

    Ok(())
}

async fn capture_state(
    config: &Config,
    output_path: &str,
    do_anonymize: bool,
) -> anyhow::Result<()> {
    let auth = Arc::new(AuthManager::new(&config.client_id, &config.tenant_id));
    if !auth.load_cached_token().await? {
        anyhow::bail!("No cached token. Run trams normally first to authenticate.");
    }
    let client = Arc::new(GraphClient::new(auth));

    let (user, teams, chats) = load_workspace(&client).await?;

    println!(
        "Fetched user: {}",
        user.display_name.as_deref().unwrap_or("?")
    );
    println!("Fetched {} teams, {} chats", teams.len(), chats.len());

    let captured_teams: Vec<CapturedTeamNode> = teams
        .into_iter()
        .map(|(team, channels)| CapturedTeamNode { team, channels })
        .collect();

    // Fetch messages for first 3 channels + first 3 chats.
    let mut conversations = Vec::new();

    let mut channel_list: Vec<(String, String, String)> = Vec::new();
    for node in &captured_teams {
        for ch in &node.channels {
            let name = ch.display_name.clone().unwrap_or_else(|| "unknown".into());
            channel_list.push((node.team.id.clone(), ch.id.clone(), name));
        }
    }

    for (team_id, channel_id, name) in channel_list.iter().take(3) {
        println!("Fetching messages for channel: {name}");
        match client.list_channel_messages(team_id, channel_id).await {
            Ok((messages, _next_link)) => {
                conversations.push(CapturedConversation {
                    kind: "channel".into(),
                    id: format!("{team_id}:{channel_id}"),
                    name: name.clone(),
                    messages,
                });
            }
            Err(e) => {
                eprintln!("  Failed to fetch channel {name}: {e}");
            }
        }
    }

    for chat in chats.iter().take(3) {
        let name = chat.topic.as_deref().unwrap_or("chat");
        println!("Fetching messages for chat: {name}");
        match client.list_chat_messages(&chat.id).await {
            Ok((messages, _next_link)) => {
                conversations.push(CapturedConversation {
                    kind: "chat".into(),
                    id: chat.id.clone(),
                    name: name.to_string(),
                    messages,
                });
            }
            Err(e) => {
                eprintln!("  Failed to fetch chat {name}: {e}");
            }
        }
    }

    let mut state = CapturedState {
        user,
        teams: captured_teams,
        chats,
        conversations,
    };

    if do_anonymize {
        trams_tui::capture::anonymize(&mut state);
        println!("Anonymized captured data.");
    }

    let json = serde_json::to_string_pretty(&state)?;
    std::fs::write(output_path, &json)?;
    println!(
        "Captured state written to {output_path} ({} bytes)",
        json.len()
    );

    Ok(())
}
