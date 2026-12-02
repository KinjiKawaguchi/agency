use crate::{ReadMessage, skeleton_bar};
use gpui::{Div, Modifiers, TestAppContext, Window, div, prelude::*, px, rgba};

struct Scene {
    rich: bool,
    actions: usize,
}

fn slot(name: &'static str) -> Div {
    div()
        .debug_selector(move || name.into())
        .w(px(80.))
        .h(px(20.))
}

impl Render for Scene {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let message = ReadMessage::new(slot("title")).when(self.rich, |message| {
            message
                .leading(slot("leading"))
                .description(slot("description"))
                .action(
                    slot("action")
                        .id("action")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.actions += 1;
                            cx.notify();
                        })),
                )
        });
        div()
            .flex()
            .flex_col()
            .child(message)
            .child(skeleton_bar(px(73.), rgba(0x8899aa44).into()).debug_selector(|| "bar".into()))
    }
}

#[gpui::test]
fn slots_keep_their_order_and_deliver_the_callers_action(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, _| Scene {
        rich: true,
        actions: 0,
    });
    let leading = cx.debug_bounds("leading");
    let title = cx.debug_bounds("title");
    let description = cx.debug_bounds("description");
    let action = cx.debug_bounds("action");
    assert!(
        leading.is_some(),
        "the caller's leading element must be rendered"
    );
    assert!(title.is_some(), "the caller's title must be rendered");
    assert!(
        description.is_some(),
        "the caller's description must be rendered"
    );
    assert!(action.is_some(), "the caller's action must be rendered");
    let [leading, title, description, action] =
        [leading, title, description, action].map(Option::unwrap);
    assert!(
        leading.bottom() < title.origin.y,
        "leading comes before title with a gap"
    );
    assert!(
        title.bottom() < description.origin.y,
        "title comes before description with a gap"
    );
    assert!(
        description.bottom() < action.origin.y,
        "description comes before action with a gap"
    );
    assert_eq!(view.read_with(cx, |view, _| view.actions), 0);
    cx.simulate_click(action.center(), Modifiers::default());
    cx.run_until_parked();
    assert_eq!(
        view.read_with(cx, |view, _| view.actions),
        1,
        "the caller owns the action"
    );
}

#[gpui::test]
fn optional_slots_are_absent_when_not_supplied(cx: &mut TestAppContext) {
    let (_, cx) = cx.add_window_view(|_, _| Scene {
        rich: false,
        actions: 0,
    });
    assert!(cx.debug_bounds("title").is_some());
    assert!(cx.debug_bounds("leading").is_none());
    assert!(cx.debug_bounds("description").is_none());
    assert!(cx.debug_bounds("action").is_none());
}

#[gpui::test]
fn placeholder_keeps_the_requested_width_and_value_height(cx: &mut TestAppContext) {
    let (_, cx) = cx.add_window_view(|_, _| Scene {
        rich: false,
        actions: 0,
    });
    let bar = cx.debug_bounds("bar");
    assert!(bar.is_some(), "the placeholder must be rendered");
    let bar = bar.unwrap();
    assert_eq!(
        bar.size.width,
        px(73.),
        "the caller chooses the placeholder width"
    );
    assert_eq!(
        bar.size.height,
        px(9.),
        "the placeholder has the value bar height"
    );
}
