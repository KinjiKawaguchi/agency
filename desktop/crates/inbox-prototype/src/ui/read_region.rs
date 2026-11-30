use super::InboxView;
use gpui::{AnyElement, Div, FontWeight, div, prelude::*, px, rgba};
use gpui_component::{ActiveTheme, button::*};
use inbox_model::{Kind, ReadState, requests};

pub(super) fn bar(width: f32) -> Div {
    div()
        .w(px(width))
        .h(px(9.))
        .rounded_sm()
        .bg(rgba(0x8899aa44))
}

fn loading() -> Div {
    div()
        .debug_selector(|| "loading".into())
        .p_4()
        .children(Kind::ALL.map(|kind| {
            div()
                .flex()
                .flex_col()
                .gap_3()
                .mb_5()
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .items_center()
                        .child(kind.label())
                        .child(bar(30.)),
                )
                .children((0..2).map(|_| {
                    div()
                        .flex()
                        .flex_col()
                        .gap_3()
                        .py_3()
                        .child(bar(100.))
                        .child(bar(230.))
                        .child(bar(180.))
                }))
        }))
}

impl InboxView {
    pub(super) fn read_region(&self, cx: &mut Context<Self>) -> AnyElement {
        match &self.state.read {
            ReadState::Loading => loading().into_any_element(),
            ReadState::Failed(reason) => self.failure(reason, cx).into_any_element(),
            ReadState::Ready(_) if self.state.visible().is_empty() => {
                self.empty(cx).into_any_element()
            }
            ReadState::Ready(_) => self.grouped_list(cx).into_any_element(),
        }
    }

    fn failure(&self, reason: &str, cx: &mut Context<Self>) -> Div {
        div()
            .debug_selector(|| "failed".into())
            .p_5()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Could not read requests"),
            )
            .child(reason.to_owned())
            .child(
                Button::new("retry")
                    .label("Read again")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.state = this.state.with_read(ReadState::Ready(requests()));
                        cx.notify();
                    })),
            )
    }

    fn empty(&self, cx: &mut Context<Self>) -> Div {
        let filtered = self.state.filters.count() > 0;
        div()
            .debug_selector(|| "empty".into())
            .p_5()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .text_2xl()
                    .text_color(cx.theme().muted_foreground)
                    .child("○"),
            )
            .child(div().font_weight(FontWeight::SEMIBOLD).child(if filtered {
                "No matching requests"
            } else {
                "No requests"
            }))
            .child(if filtered {
                "No requests match these conditions."
            } else {
                "There is nothing to decide right now."
            })
            .when(filtered, |el| {
                el.child(
                    Button::new("clear-empty")
                        .label("Clear all conditions")
                        .on_click(
                            cx.listener(|this, _, window, cx| this.clear_filters(window, cx)),
                        ),
                )
            })
    }
}
