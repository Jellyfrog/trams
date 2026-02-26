use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::app::{AppMode, InputMode};

/// Actions that can be triggered by key bindings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    Quit,
    /// Move selection up in sidebar or messages.
    Up,
    /// Move selection down in sidebar or messages.
    Down,
    /// Select / enter the current item.
    Select,
    /// Go back / cancel.
    Back,
    /// Switch focus between sidebar and messages.
    ToggleFocus,
    /// Next channel/chat (Ctrl-n).
    NextChannel,
    /// Previous channel/chat (Ctrl-p).
    PrevChannel,
    /// Jump to next unread (Alt-a).
    NextUnread,
    /// Open channel switcher (Ctrl-g).
    ChannelSwitcher,
    /// Enter message select mode (Ctrl-s).
    MessageSelectMode,
    /// Send the current input message.
    SendMessage,
    /// Toggle multi-line input (Alt-e).
    ToggleMultiLine,
    /// Insert a character into the input buffer.
    InsertChar(char),
    /// Delete character before cursor.
    Backspace,
    /// Delete character at cursor.
    Delete,
    /// Move cursor left.
    CursorLeft,
    /// Move cursor right.
    CursorRight,
    /// Move cursor to start of line.
    Home,
    /// Move cursor to end of line.
    End,
    /// Collapse/expand a team in the sidebar.
    ToggleCollapse,
    /// Reply to selected message.
    Reply,
    /// Open reaction picker.
    React,
    /// Page up in message view.
    PageUp,
    /// Page down in message view.
    PageDown,
    /// Toggle help overlay.
    Help,
    /// Toggle debug overlay.
    Debug,
    /// Open presence/status picker.
    SetPresence,
    /// Edit the selected message.
    EditMessage,
    /// Delete the selected message.
    DeleteMessage,
    /// Yank (copy) selected message content to clipboard.
    YankMessage,
    /// Open URLs found in the selected message.
    OpenUrl,
    /// Open the first attachment of the selected message.
    OpenAttachment,
    /// Navigate input cursor one word left.
    WordLeft,
    /// Navigate input cursor one word right.
    WordRight,
    /// Recall previous input from history.
    HistoryPrev,
    /// Recall next input from history.
    HistoryNext,
    /// No action for this key.
    None,
}

/// Resolve a key event to an action based on current app mode.
pub fn resolve(key: KeyEvent, mode: &AppMode, input_mode: &InputMode) -> Action {
    // Global bindings.
    if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('q') {
        return Action::Quit;
    }
    if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('h') {
        return Action::Help;
    }
    if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('d') {
        return Action::Debug;
    }
    if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('e') {
        return Action::SetPresence;
    }

    match mode {
        AppMode::Setup => Action::Quit, // any key exits
        AppMode::Authenticating => {
            if key.code == KeyCode::Esc {
                Action::Quit
            } else {
                Action::None
            }
        }
        AppMode::Normal => resolve_normal(key),
        AppMode::Input => resolve_input(key, input_mode),
        AppMode::ChannelSwitcher => resolve_switcher(key),
        AppMode::MessageSelect => resolve_message_select(key),
        AppMode::ReactionPicker => resolve_reaction_picker(key),
        AppMode::PresencePicker => resolve_presence_picker(key),
        AppMode::Help => resolve_help(key),
        AppMode::Debug => resolve_debug(key),
    }
}

fn resolve_normal(key: KeyEvent) -> Action {
    match (key.modifiers, key.code) {
        (KeyModifiers::NONE, KeyCode::Tab) => Action::ToggleFocus,
        (KeyModifiers::CONTROL, KeyCode::Char('n')) => Action::NextChannel,
        (KeyModifiers::CONTROL, KeyCode::Char('p')) => Action::PrevChannel,
        (KeyModifiers::ALT, KeyCode::Char('a')) => Action::NextUnread,
        (KeyModifiers::CONTROL, KeyCode::Char('g')) => Action::ChannelSwitcher,
        (KeyModifiers::CONTROL, KeyCode::Char('s')) => Action::MessageSelectMode,
        (KeyModifiers::NONE, KeyCode::Up | KeyCode::Char('k')) => Action::Up,
        (KeyModifiers::NONE, KeyCode::Down | KeyCode::Char('j')) => Action::Down,
        (KeyModifiers::NONE, KeyCode::Enter) => Action::Select,
        (KeyModifiers::NONE, KeyCode::Esc) => Action::Back,
        (KeyModifiers::NONE, KeyCode::Char('i')) => Action::SendMessage, // enters input mode
        (KeyModifiers::NONE, KeyCode::Left) => Action::ToggleCollapse,
        (KeyModifiers::NONE, KeyCode::Right) => Action::Select,
        (KeyModifiers::NONE, KeyCode::PageUp) => Action::PageUp,
        (KeyModifiers::NONE, KeyCode::PageDown) => Action::PageDown,
        _ => Action::None,
    }
}

fn resolve_input(key: KeyEvent, _input_mode: &InputMode) -> Action {
    match (key.modifiers, key.code) {
        (KeyModifiers::NONE, KeyCode::Enter) => Action::SendMessage,
        (KeyModifiers::NONE, KeyCode::Esc) => Action::Back,
        (KeyModifiers::ALT, KeyCode::Char('e')) => Action::ToggleMultiLine,
        (KeyModifiers::NONE, KeyCode::Backspace) => Action::Backspace,
        (KeyModifiers::NONE, KeyCode::Delete) => Action::Delete,
        (KeyModifiers::CONTROL, KeyCode::Left) => Action::WordLeft,
        (KeyModifiers::CONTROL, KeyCode::Right) => Action::WordRight,
        (KeyModifiers::ALT, KeyCode::Char('b')) => Action::WordLeft,
        (KeyModifiers::ALT, KeyCode::Char('f')) => Action::WordRight,
        (KeyModifiers::NONE, KeyCode::Left) => Action::CursorLeft,
        (KeyModifiers::NONE, KeyCode::Right) => Action::CursorRight,
        (KeyModifiers::NONE, KeyCode::Up) => Action::HistoryPrev,
        (KeyModifiers::NONE, KeyCode::Down) => Action::HistoryNext,
        (KeyModifiers::NONE, KeyCode::Home) | (KeyModifiers::CONTROL, KeyCode::Char('a')) => {
            Action::Home
        }
        (KeyModifiers::NONE, KeyCode::End) | (KeyModifiers::CONTROL, KeyCode::Char('e')) => {
            Action::End
        }
        (KeyModifiers::NONE, KeyCode::Char(c)) => Action::InsertChar(c),
        (KeyModifiers::SHIFT, KeyCode::Char(c)) => Action::InsertChar(c),
        _ => Action::None,
    }
}

fn resolve_switcher(key: KeyEvent) -> Action {
    match (key.modifiers, key.code) {
        (KeyModifiers::NONE, KeyCode::Esc) => Action::Back,
        (KeyModifiers::NONE, KeyCode::Enter) => Action::Select,
        (KeyModifiers::NONE, KeyCode::Up) => Action::Up,
        (KeyModifiers::NONE, KeyCode::Down) => Action::Down,
        (KeyModifiers::NONE, KeyCode::Backspace) => Action::Backspace,
        (KeyModifiers::NONE, KeyCode::Char(c)) => Action::InsertChar(c),
        _ => Action::None,
    }
}

fn resolve_message_select(key: KeyEvent) -> Action {
    match (key.modifiers, key.code) {
        (KeyModifiers::NONE, KeyCode::Esc | KeyCode::Char('q')) => Action::Back,
        (KeyModifiers::CONTROL, KeyCode::Char('c')) => Action::Back,
        (KeyModifiers::NONE, KeyCode::Up | KeyCode::Char('k')) => Action::Up,
        (KeyModifiers::NONE, KeyCode::Down | KeyCode::Char('j')) => Action::Down,
        (KeyModifiers::NONE, KeyCode::Char('r')) => Action::Reply,
        (KeyModifiers::SHIFT, KeyCode::Char('E')) => Action::React,
        (KeyModifiers::NONE, KeyCode::Char('e')) => Action::EditMessage,
        (KeyModifiers::NONE, KeyCode::Char('d')) => Action::DeleteMessage,
        (KeyModifiers::NONE, KeyCode::Char('y')) => Action::YankMessage,
        (KeyModifiers::NONE, KeyCode::Char('o')) => Action::OpenUrl,
        (KeyModifiers::NONE, KeyCode::Char('a')) => Action::OpenAttachment,
        (KeyModifiers::NONE, KeyCode::Left | KeyCode::Char('c')) => Action::ToggleCollapse,
        (KeyModifiers::NONE, KeyCode::PageUp) => Action::PageUp,
        (KeyModifiers::NONE, KeyCode::PageDown) => Action::PageDown,
        _ => Action::None,
    }
}

fn resolve_reaction_picker(key: KeyEvent) -> Action {
    match (key.modifiers, key.code) {
        (KeyModifiers::NONE, KeyCode::Esc) => Action::Back,
        (KeyModifiers::NONE, KeyCode::Enter) => Action::Select,
        (KeyModifiers::NONE, KeyCode::Left | KeyCode::Char('h')) => Action::CursorLeft,
        (KeyModifiers::NONE, KeyCode::Right | KeyCode::Char('l')) => Action::CursorRight,
        _ => Action::None,
    }
}

fn resolve_help(_key: KeyEvent) -> Action {
    Action::Back // any key closes help
}

fn resolve_presence_picker(key: KeyEvent) -> Action {
    match (key.modifiers, key.code) {
        (KeyModifiers::NONE, KeyCode::Esc) => Action::Back,
        (KeyModifiers::NONE, KeyCode::Enter) => Action::Select,
        (KeyModifiers::NONE, KeyCode::Up | KeyCode::Char('k')) => Action::Up,
        (KeyModifiers::NONE, KeyCode::Down | KeyCode::Char('j')) => Action::Down,
        _ => Action::None,
    }
}

fn resolve_debug(key: KeyEvent) -> Action {
    match (key.modifiers, key.code) {
        (KeyModifiers::NONE, KeyCode::Esc) => Action::Back,
        (KeyModifiers::NONE, KeyCode::Up | KeyCode::Char('k')) => Action::Up,
        (KeyModifiers::NONE, KeyCode::Down | KeyCode::Char('j')) => Action::Down,
        (KeyModifiers::NONE, KeyCode::Char('d')) => Action::DeleteMessage,
        _ => Action::None,
    }
}
