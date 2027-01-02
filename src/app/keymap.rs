use gpui::{App, KeyBinding};

use super::actions::*;

pub const EDITOR_KEY_CONTEXT: &str = "MarkdownEditor";

#[cfg(target_os = "macos")]
macro_rules! primary {
    ($key:literal) => {
        concat!("cmd-", $key)
    };
}

#[cfg(not(target_os = "macos"))]
macro_rules! primary {
    ($key:literal) => {
        concat!("ctrl-", $key)
    };
}

#[cfg(target_os = "macos")]
macro_rules! word_mod {
    ($key:literal) => {
        concat!("alt-", $key)
    };
}

#[cfg(not(target_os = "macos"))]
macro_rules! word_mod {
    ($key:literal) => {
        concat!("ctrl-", $key)
    };
}

/// Registers cross-platform default keybindings (`cmd` on macOS, `ctrl` elsewhere).
pub fn register_keybindings(cx: &mut App) {
    cx.bind_keys([
        // Window / Workspace shortcuts
        KeyBinding::new(primary!("n"), NewNote, None),
        KeyBinding::new(primary!("t"), NewNote, None),
        KeyBinding::new(primary!("o"), OpenNote, None),
        KeyBinding::new(primary!("s"), SaveNote, None),
        KeyBinding::new(primary!("shift-s"), SaveNoteAs, None),
        KeyBinding::new(primary!("shift-g"), SyncNow, None),
        KeyBinding::new(primary!("b"), ToggleSidebar, None),
        KeyBinding::new(primary!("shift-l"), ToggleNoteList, None),
        KeyBinding::new(primary!("i"), ToggleProperties, None),
        KeyBinding::new("alt-left", NavigateBack, None),
        KeyBinding::new("alt-right", NavigateForward, None),
        KeyBinding::new(primary!("k"), OpenCommandPalette, None),
        KeyBinding::new(primary!(","), OpenSettings, None),
        KeyBinding::new(primary!("shift-z"), ToggleZenMode, None),
        KeyBinding::new("f11", ToggleZenMode, None),
        KeyBinding::new(primary!("w"), CloseTab, None),
        KeyBinding::new("ctrl-tab", NextTab, None),
        KeyBinding::new("ctrl-shift-tab", PrevTab, None),
        KeyBinding::new("escape", DismissToast, None),
        // Editor shortcuts
        KeyBinding::new(primary!("z"), Undo, Some(EDITOR_KEY_CONTEXT)),
        KeyBinding::new(primary!("y"), Redo, Some(EDITOR_KEY_CONTEXT)),
        KeyBinding::new(primary!("x"), Cut, Some(EDITOR_KEY_CONTEXT)),
        KeyBinding::new(primary!("c"), Copy, Some(EDITOR_KEY_CONTEXT)),
        KeyBinding::new(primary!("v"), Paste, Some(EDITOR_KEY_CONTEXT)),
        KeyBinding::new(primary!("a"), SelectAll, Some(EDITOR_KEY_CONTEXT)),
        KeyBinding::new("left", MoveLeft, Some(EDITOR_KEY_CONTEXT)),
        KeyBinding::new("right", MoveRight, Some(EDITOR_KEY_CONTEXT)),
        KeyBinding::new(word_mod!("left"), MoveWordLeft, Some(EDITOR_KEY_CONTEXT)),
        KeyBinding::new(word_mod!("right"), MoveWordRight, Some(EDITOR_KEY_CONTEXT)),
        KeyBinding::new("up", MoveUp, Some(EDITOR_KEY_CONTEXT)),
        KeyBinding::new("down", MoveDown, Some(EDITOR_KEY_CONTEXT)),
        KeyBinding::new("shift-left", SelectLeft, Some(EDITOR_KEY_CONTEXT)),
        KeyBinding::new("shift-right", SelectRight, Some(EDITOR_KEY_CONTEXT)),
        KeyBinding::new(word_mod!("shift-left"), SelectWordLeft, Some(EDITOR_KEY_CONTEXT)),
        KeyBinding::new(word_mod!("shift-right"), SelectWordRight, Some(EDITOR_KEY_CONTEXT)),
        KeyBinding::new("shift-up", SelectUp, Some(EDITOR_KEY_CONTEXT)),
        KeyBinding::new("shift-down", SelectDown, Some(EDITOR_KEY_CONTEXT)),
        KeyBinding::new("home", LineHome, Some(EDITOR_KEY_CONTEXT)),
        KeyBinding::new("end", LineEnd, Some(EDITOR_KEY_CONTEXT)),
        KeyBinding::new("backspace", Backspace, Some(EDITOR_KEY_CONTEXT)),
        KeyBinding::new("delete", Delete, Some(EDITOR_KEY_CONTEXT)),
        KeyBinding::new(word_mod!("backspace"), DeleteWordLeft, Some(EDITOR_KEY_CONTEXT)),
        KeyBinding::new(word_mod!("delete"), DeleteWordRight, Some(EDITOR_KEY_CONTEXT)),
        KeyBinding::new("enter", InsertNewline, Some(EDITOR_KEY_CONTEXT)),
        KeyBinding::new("tab", InsertTab, Some(EDITOR_KEY_CONTEXT)),
    ]);
}
