#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::io::Write;
use std::path::Path;

use chrono::Utc;
use gpui::{App, AppContext, Bounds, TitlebarOptions, WindowBounds, WindowOptions, px, size};
use gpui_platform::application;

use folio::app::config::Config;
use folio::app::keymap::register_keybindings;
use folio::app::theme::Theme;
use folio::storage::platform::app_config_dir;
use folio::ui::window::NotepadWindow;

fn write_startup_error(dir: &Path, message: &str) {
    if std::fs::create_dir_all(dir).is_err() {
        return;
    }
    let log_path = dir.join("folio-startup.log");
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(log_path)
    {
        let ts = Utc::now().format("%Y-%m-%d %H:%M:%S UTC");
        let _ = writeln!(file, "[{ts}] {message}");
    }
}

fn main() {
    application().run(|cx: &mut App| {
        let config = Config::load_or_default();
        let theme = Theme::with_config(&config);
        cx.set_global(config);
        cx.set_global(theme);

        register_keybindings(cx);

        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();

        let bounds = Bounds::centered(None, size(px(1200.0), px(760.0)), cx);
        if let Err(err) = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some("FOLIO".into()),
                    appears_transparent: true,
                    ..Default::default()
                }),
                ..Default::default()
            },
            |window, cx| cx.new(|cx| NotepadWindow::new(window, cx)),
        ) {
            let msg = format!("failed to open window: {err:#}");
            eprintln!("{msg}");
            if let Some(dir) = app_config_dir() {
                write_startup_error(&dir, &msg);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn write_startup_error_creates_dir_and_appends_log_entry() {
        let dir = tempfile::tempdir().unwrap();
        let nested = dir.path().join("nested_cfg");
        write_startup_error(&nested, "failed to open window: test error");
        let log = std::fs::read_to_string(nested.join("folio-startup.log")).unwrap();
        assert!(log.contains("failed to open window: test error"));
    }
}
