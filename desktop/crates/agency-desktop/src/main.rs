//! The Agency app for Windows and Linux.
//!
//! `agency-desktop --smoke` is the release builds' start test: it opens the window, waits until a frame has been drawn
//! and shown, and exits 0. Anything else exits non-zero: 1 when the window cannot open or no frame is shown within
//! 30 seconds, 2 for unknown arguments. It reads no node, account or network and writes no data.
// A Windows app with no console window; test builds keep theirs so that cargo reads their output.
#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]

mod app;
#[cfg(feature = "capture-fixtures")]
mod capture_ended;
#[cfg(feature = "capture-fixtures")]
mod capture_fixtures;
#[cfg(feature = "capture-fixtures")]
mod capture_waiting;
mod colors;
mod ended;
mod frame;
mod inbox;
mod launch;
mod pair;
mod preferences;
mod reads;
mod replies;
mod shell;
mod signin;
mod smoke;
mod standard_error;
mod startup;
mod talk;
#[cfg(test)]
mod wrapping_tests;

use gpui::{
    App, Application, Bounds, TitlebarOptions, WindowBounds, WindowOptions, prelude::*, px, size,
};
use gpui_component::{Root, Theme, ThemeMode};
use launch::Mode;
use std::process::ExitCode;

const APP_ID: &str = "agency-desktop";

fn main() -> ExitCode {
    #[cfg(feature = "capture-fixtures")]
    let (args, has_capture_signer) = match capture_fixtures::take_flag(std::env::args_os().skip(1))
    {
        Ok(taken) => taken,
        Err(usage) => {
            eprintln!("{usage}");
            return ExitCode::from(2);
        }
    };
    #[cfg(feature = "capture-fixtures")]
    match capture_ended::start_of(&args) {
        Ok(Some(start)) => return capture_ended::run(start),
        Ok(None) => {}
        Err(usage) => {
            eprintln!("{usage}");
            return ExitCode::from(2);
        }
    }
    #[cfg(feature = "capture-fixtures")]
    match capture_waiting::start_of(&args) {
        Ok(Some(start)) => return capture_waiting::run(start),
        Ok(None) => {}
        Err(usage) => {
            eprintln!("{usage}");
            return ExitCode::from(2);
        }
    }
    #[cfg(not(feature = "capture-fixtures"))]
    let args = std::env::args_os().skip(1);
    let mode = match Mode::from_args(args) {
        Ok(mode) => mode,
        Err(usage) => {
            eprintln!("{usage}");
            return ExitCode::from(2);
        }
    };
    #[cfg(feature = "capture-fixtures")]
    if let Err(usage) = capture_fixtures::check(has_capture_signer, &mode) {
        eprintln!("{usage}");
        return ExitCode::from(2);
    }
    match mode {
        Mode::Smoke => smoke::start(),
        // A development run is one that hosted captures check: the renderer's lines go into their logs.
        Mode::Development { .. } | Mode::Node { .. } => standard_error::start(),
        Mode::Normal => {}
    }
    // Before the first window: the window and the notifications are then one app's on Windows.
    desktop_notify::claim_app_id();
    Application::new().run(move |cx| {
        gpui_component::init(cx);
        inbox::bind_keys(cx);
        Theme::sync_system_appearance(None, cx);
        if let Mode::Development {
            is_dark: Some(is_dark),
            ..
        }
        | Mode::Node {
            is_dark: Some(is_dark),
            ..
        } = mode
        {
            let theme = if is_dark {
                ThemeMode::Dark
            } else {
                ThemeMode::Light
            };
            Theme::change(theme, None, cx);
        }
        #[cfg(feature = "capture-fixtures")]
        open_window(mode, has_capture_signer, cx);
        #[cfg(not(feature = "capture-fixtures"))]
        open_window(mode, cx);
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

/// The app's window: its size, its place, its title and what the system calls the app.
fn window_options(cx: &App) -> WindowOptions {
    let bounds = Bounds::centered(None, size(px(1000.), px(720.)), cx);
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions {
            title: Some("Agency".into()),
            ..Default::default()
        }),
        app_id: Some(APP_ID.into()),
        ..Default::default()
    }
}

/// Opens the app's window, or ends the process with status 1 when it cannot.
fn open_window(
    mode: Mode,
    #[cfg(feature = "capture-fixtures")] has_capture_signer: bool,
    cx: &mut App,
) {
    let options = window_options(cx);
    let opened = cx.open_window(options, |window, cx| match mode.clone() {
        Mode::Node { origin, words, .. } => {
            let bridge = signin::Bridge::serve(signin::System, cx);
            let app = cx.new(|cx| app::AppView::new(origin, words, bridge, window, cx));
            cx.new(|cx| Root::new(app, window, cx))
        }
        // The account stands in for the sign-in step: its inbox read checks discovery first.
        Mode::Development {
            address,
            words,
            account: Some(account),
            ..
        } => {
            #[cfg(feature = "capture-fixtures")]
            let signing = has_capture_signer
                .then(|| capture_fixtures::signing(&account, &address))
                .flatten();
            let inbox =
                cx.new(|cx| inbox::InboxView::development(account, address, words, window, cx));
            #[cfg(feature = "capture-fixtures")]
            if let Some(signing) = signing {
                inbox.update(cx, |view, cx| view.set_signing(signing, cx));
            }
            cx.new(|cx| Root::new(inbox, window, cx))
        }
        _ => {
            let shell = cx.new(|cx| shell::Shell::new(mode.clone(), cx));
            cx.new(|cx| Root::new(shell, window, cx))
        }
    });
    let window = match opened {
        Ok(window) => window,
        Err(error) => {
            eprintln!("agency-desktop: the window could not open: {error:#}");
            std::process::exit(1);
        }
    };
    if mode == Mode::Smoke {
        smoke::say("the window is open");
    }
    // Raise and focus the new window. On X11 this also brings the first event after the window is mapped: GPUI
    // reads the map notice while it waits for the map request's reply, and starts requesting frames only once a
    // later event wakes its loop, which a system without a window manager never sends otherwise.
    window
        .update(cx, |_, window, _| window.activate_window())
        .ok();
}
