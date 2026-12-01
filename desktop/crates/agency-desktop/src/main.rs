//! The Agency app for Windows and Linux.
//!
//! `agency-desktop --smoke` is the release builds' start test: it opens the window, waits until a frame has been drawn
//! and shown, and exits 0. Anything else exits non-zero: 1 when the window cannot open or no frame is shown within
//! 30 seconds, 2 for unknown arguments. It reads no node, account or network and writes no data.
// A Windows app with no console window; test builds keep theirs so that cargo reads their output.
#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]

mod launch;
mod shell;

use gpui::{
    Application, Bounds, TitlebarOptions, WindowBounds, WindowOptions, prelude::*, px, size,
};
use gpui_component::{Root, Theme};
use launch::Mode;
use std::process::ExitCode;

const APP_ID: &str = "agency-desktop";

fn main() -> ExitCode {
    let mode = match Mode::from_args(std::env::args_os().skip(1)) {
        Ok(mode) => mode,
        Err(usage) => {
            eprintln!("{usage}");
            return ExitCode::from(2);
        }
    };
    if mode == Mode::Smoke {
        launch::fail_after(
            launch::SMOKE_DEADLINE,
            format!(
                "agency-desktop --smoke: no frame was shown within {} seconds",
                launch::SMOKE_DEADLINE.as_secs()
            ),
        );
    }
    Application::new().run(move |cx| {
        gpui_component::init(cx);
        Theme::sync_system_appearance(None, cx);
        let bounds = Bounds::centered(None, size(px(1000.), px(720.)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(TitlebarOptions {
                title: Some("Agency".into()),
                ..Default::default()
            }),
            app_id: Some(APP_ID.into()),
            ..Default::default()
        };
        let opened = cx.open_window(options, |window, cx| {
            let shell = cx.new(|_| shell::Shell::new(mode == Mode::Smoke));
            cx.new(|cx| Root::new(shell, window, cx))
        });
        if let Err(error) = opened {
            eprintln!("agency-desktop: the window could not open: {error:#}");
            std::process::exit(1);
        }
        cx.on_window_closed(|cx| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        cx.activate(true);
    });
    ExitCode::SUCCESS
}
