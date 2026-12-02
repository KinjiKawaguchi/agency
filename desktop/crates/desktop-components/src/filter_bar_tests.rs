use crate::FilterBar;
use gpui::{Div, Modifiers, TestAppContext, Window, div, prelude::*, px};

struct Scene {
    width: f32,
    rich: bool,
    actions: usize,
}

fn slot(name: &'static str) -> Div {
    div()
        .debug_selector(move || name.into())
        .w(px(60.))
        .h(px(20.))
}

impl Render for Scene {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let trigger = slot("trigger")
            .id("trigger")
            .on_click(cx.listener(|this, _, _, cx| {
                this.actions += 1;
                cx.notify();
            }));
        let bar = FilterBar::new(slot("search").w_full(), trigger).when(self.rich, |bar| {
            bar.choices(slot("choices"))
                .conditions(slot("conditions"))
                .summary(slot("summary"))
        });
        div().w(px(self.width)).child(bar)
    }
}

#[gpui::test]
fn filter_slots_keep_their_order_and_call_the_supplied_action(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, _| Scene {
        width: 320.,
        rich: true,
        actions: 0,
    });
    let slots =
        ["search", "trigger", "choices", "conditions", "summary"].map(|name| cx.debug_bounds(name));
    assert!(
        slots.iter().all(Option::is_some),
        "all supplied slots render"
    );
    let [search, trigger, choices, conditions, summary] = slots.map(Option::unwrap);
    assert!(search.right() < trigger.origin.x, "search precedes trigger");
    assert_eq!(search.origin.y, trigger.origin.y, "controls share a row");
    assert!(
        trigger.bottom() < choices.origin.y,
        "choices follow controls"
    );
    assert!(
        choices.bottom() < conditions.origin.y,
        "conditions follow choices"
    );
    assert!(
        conditions.bottom() < summary.origin.y,
        "summary follows conditions"
    );
    cx.simulate_click(trigger.center(), Modifiers::default());
    cx.run_until_parked();
    assert_eq!(view.read_with(cx, |view, _| view.actions), 1);
}

#[gpui::test]
fn filter_search_fills_the_space_left_by_the_trigger(cx: &mut TestAppContext) {
    for width in [220., 420.] {
        let (_, cx) = cx.add_window_view(|_, _| Scene {
            width,
            rich: false,
            actions: 0,
        });
        let search = cx.debug_bounds("search").expect("search rendered");
        let trigger = cx.debug_bounds("trigger").expect("trigger rendered");
        assert_eq!(trigger.size.width, px(60.), "trigger keeps its width");
        assert_eq!(trigger.right() - search.origin.x, px(width));
        assert_eq!(search.size.width, px(width - 60. - 8.));
        for name in ["choices", "conditions", "summary"] {
            assert!(cx.debug_bounds(name).is_none(), "absent slots stay absent");
        }
    }
}
