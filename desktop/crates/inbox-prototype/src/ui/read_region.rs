use super::InboxView;
use desktop_words::Words;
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

fn loading(words: Words) -> Div {
    div()
        .debug_selector(|| "loading".into())
        .p_4()
        .child(words.loading())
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
                        .child(super::kind_label(words, kind))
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
            ReadState::Loading => loading(self.words).into_any_element(),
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
                    .child(self.words.failed_title()),
            )
            .when(!reason.is_empty(), |el| el.child(reason.to_owned()))
            .child(
                Button::new("retry")
                    .label(self.words.retry())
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
                self.words.no_match_title()
            } else {
                self.words.empty_title()
            }))
            .child(if filtered {
                self.words.no_match_text()
            } else {
                self.words.empty_text()
            })
            .when(filtered, |el| {
                el.child(
                    Button::new("clear-empty")
                        .label(self.words.no_match_clear())
                        .on_click(
                            cx.listener(|this, _, window, cx| this.clear_filters(window, cx)),
                        ),
                )
            })
    }
}
