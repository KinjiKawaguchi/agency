use super::{Check, Phase, Shell};
use crate::launch::Mode;
use desktop_client::Compatibility;
use desktop_words::Words;
use gpui::{AppContext, Entity, Modifiers, TestAppContext, VisualTestContext};
use gpui_component::Root;
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

fn setup(
    cx: &mut TestAppContext,
    phase: Phase,
    check: Option<Check>,
) -> (Entity<Shell>, &mut VisualTestContext) {
    cx.update(gpui_component::init);
    let mut view = None;
    let (_, visual) = cx.add_window_view(|window, cx| {
        let shell = cx.new(|cx| {
            let mut shell = Shell::new(Mode::Normal, cx);
            shell.phase = Some(phase);
            shell.words = Words::Japanese;
            shell.check = check;
            shell
        });
        view = Some(shell.clone());
        Root::new(shell, window, cx)
    });
    (view.unwrap(), visual)
}

#[gpui::test]
fn normal_and_smoke_start_without_a_transport_or_read(cx: &mut TestAppContext) {
    for mode in [Mode::Normal, Mode::Smoke] {
        let shell = cx.new(|cx| Shell::new(mode.clone(), cx));
        shell.read_with(cx, |shell, _| {
            assert!(shell.phase.is_none());
            assert!(shell.check.is_none());
            assert!(shell.task.is_none());
            assert_eq!(shell.quit_after_first_frame, mode == Mode::Smoke);
        });
    }
}

#[gpui::test]
fn startup_states_render_their_own_notice_and_checking_has_no_retry(cx: &mut TestAppContext) {
    for phase in [
        Phase::Checking,
        Phase::Compatible,
        Phase::Unreported,
        Phase::UpdateApp,
        Phase::UpdateNode,
        Phase::Failed,
    ] {
        let (_, visual) = setup(cx, phase, None);
        assert!(
            visual.debug_bounds(phase.selector()).is_some(),
            "the state notice is rendered"
        );
        assert_eq!(
            visual.debug_bounds("startup-retry").is_some(),
            phase != Phase::Checking
        );
    }
}

#[gpui::test]
fn retry_runs_discovery_and_presents_its_answer(cx: &mut TestAppContext) {
    let calls = Arc::new(AtomicUsize::new(0));
    let observed = calls.clone();
    let check: Check = Arc::new(move || {
        observed.fetch_add(1, Ordering::SeqCst);
        Ok(Some(Compatibility::UpdateNode))
    });
    let (view, visual) = setup(cx, Phase::Failed, Some(check));
    let retry = visual.debug_bounds("startup-retry");
    assert!(retry.is_some());
    visual.simulate_click(retry.unwrap().center(), Modifiers::default());
    visual.run_until_parked();
    assert_eq!(
        calls.load(Ordering::SeqCst),
        1,
        "retry must run the caller's transport"
    );
    assert_eq!(
        view.read_with(visual, |shell, _| shell.phase),
        Some(Phase::UpdateNode)
    );
    assert!(visual.debug_bounds("startup-update-node").is_some());
}

#[gpui::test]
fn development_start_checks_the_address_before_any_network_read(cx: &mut TestAppContext) {
    let shell = cx.new(|cx| {
        Shell::new(
            Mode::Development {
                address: "http://127.0.0.1:4400".into(),
                words: Words::Japanese,
                account: None,
                is_dark: None,
            },
            cx,
        )
    });
    assert_eq!(
        shell.read_with(cx, |shell, _| shell.phase),
        Some(Phase::Checking)
    );
    cx.run_until_parked();
    assert_eq!(
        shell.read_with(cx, |shell, _| shell.phase),
        Some(Phase::Failed)
    );
    assert_eq!(shell.read_with(cx, |shell, _| shell.words), Words::Japanese);
}
