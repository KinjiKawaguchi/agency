mod ui;

use desktop_words::Words;
use gpui::{
    Application, Bounds, TitlebarOptions, WindowBounds, WindowOptions, prelude::*, px, size,
};
use gpui_component::{Root, Theme, ThemeMode};
use inbox_model::{ReadState, requests};

fn sample_state() -> ReadState {
    match std::env::var("PROTOTYPE_STATE").as_deref() {
        Ok("loading") => ReadState::Loading,
        Ok("empty") => ReadState::Ready(Vec::new()),
        // The node gives no reason in this sample; the region still says the read failed.
        Ok("failed") => ReadState::Failed(String::new()),
        Ok("ready") | Err(_) => ReadState::Ready(requests()),
        _ => panic!("PROTOTYPE_STATE must be ready, loading, empty or failed"),
    }
}

fn main() {
    let width = std::env::var("PROTOTYPE_WIDTH")
        .ok()
        .map(|s| {
            s.parse::<u16>()
                .expect("PROTOTYPE_WIDTH must be a whole number")
        })
        .unwrap_or(1000);
    assert!(
        (360..=2400).contains(&width),
        "PROTOTYPE_WIDTH must be between 360 and 2400"
    );
    let dark = std::env::var("PROTOTYPE_THEME").as_deref() == Ok("dark");
    let words = match std::env::var("PROTOTYPE_LOCALE").as_deref() {
        Ok("ja") => Words::Japanese,
        Ok("en") | Err(_) => Words::English,
        _ => panic!("PROTOTYPE_LOCALE must be en or ja"),
    };
    let state = sample_state();
    Application::new().run(move |cx| {
        gpui_component::init(cx);
        Theme::change(
            if dark {
                ThemeMode::Dark
            } else {
                ThemeMode::Light
            },
            None,
            cx,
        );
        cx.on_window_closed(|cx| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        let bounds = Bounds::centered(None, size(px(f32::from(width)), px(820.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some("Inbox prototype".into()),
                    ..Default::default()
                }),
                ..Default::default()
            },
            |window, cx| {
                let view = cx.new(|cx| ui::InboxView::new(state, dark, words, window, cx));
                cx.new(|cx| Root::new(view, window, cx))
            },
        )
        .expect("open the inbox window");
        cx.activate(true);
    });
}
