use gpui::{App, AppContext, Bounds, TitlebarOptions, WindowBounds, WindowOptions, px, size};
use gpui_platform::application;

use notepad::app::config::Config;
use notepad::app::keymap::register_keybindings;
use notepad::app::theme::Theme;
use notepad::ui::window::NotepadWindow;

fn main() {
    application().run(|cx: &mut App| {
        let config = Config::load_or_default();
        let theme = if config.dark_mode {
            Theme::dark()
        } else {
            Theme::light()
        };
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
                    title: Some("Markdown Notepad".into()),
                    appears_transparent: true,
                    ..Default::default()
                }),
                ..Default::default()
            },
            |window, cx| cx.new(|cx| NotepadWindow::new(window, cx)),
        ) {
            eprintln!("failed to open window: {err:#}");
        }
    });
}
