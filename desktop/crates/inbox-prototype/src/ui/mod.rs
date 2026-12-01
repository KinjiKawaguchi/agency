mod detail;
mod filter_bar;
mod grouped_list;
mod read_region;
#[cfg(test)]
mod tests;

use desktop_words::Words;
use gpui::{
    Div, Entity, FocusHandle, Focusable, FontWeight, KeyDownEvent, Modifiers, Subscription, Window,
    div, prelude::*, px,
};
use gpui_component::{
    ActiveTheme, Theme, ThemeMode,
    button::*,
    input::{InputEvent, InputState},
};
use inbox_model::{Filters, Inbox, ReadState, requests};

pub struct InboxView {
    state: Inbox,
    words: Words,
    search: Entity<InputState>,
    filters_open: bool,
    dark: bool,
    focus: FocusHandle,
    _subscriptions: Vec<Subscription>,
}

impl InboxView {
    pub fn new(
        read: ReadState,
        dark: bool,
        words: Words,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let search = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(words.search())
                .validate(|text, _| text.chars().count() <= 160)
        });
        let subscription = cx.subscribe(&search, |this, input, event, cx| {
            if matches!(event, InputEvent::Change) {
                this.state = this
                    .state
                    .with_filters(this.state.filters.with_query(&input.read(cx).value()));
                cx.notify();
            }
        });
        Self {
            state: Inbox::new(read),
            words,
            search,
            filters_open: false,
            dark,
            focus: cx.focus_handle(),
            _subscriptions: vec![subscription],
        }
    }

    fn clear_filters(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.state = self.state.with_filters(Filters::default());
        self.search
            .update(cx, |input, cx| input.set_value("", window, cx));
        cx.notify();
    }

    fn heading(&self, cx: &mut Context<Self>) -> Div {
        // Longer translated actions move below the title instead of leaving the list column.
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_2()
            .child(
                div()
                    .text_2xl()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.words.title()),
            )
            .child(
                div()
                    .debug_selector(|| "heading-actions".into())
                    .flex()
                    .gap_1()
                    .child(
                        Button::new("reload")
                            .ghost()
                            .label(self.words.retry())
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.state = this.state.with_read(ReadState::Ready(requests()));
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("theme")
                            .ghost()
                            .label(if self.dark {
                                self.words.theme_light()
                            } else {
                                self.words.theme_dark()
                            })
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.dark = !this.dark;
                                Theme::change(
                                    if this.dark {
                                        ThemeMode::Dark
                                    } else {
                                        ThemeMode::Light
                                    },
                                    Some(window),
                                    cx,
                                );
                                cx.notify();
                            })),
                    ),
            )
    }

    fn list(&self, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .flex_col()
            .size_full()
            .min_h_0()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .p_4()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .child(self.heading(cx))
                    .child(self.filter_bar(cx)),
            )
            .child(
                div()
                    .id("inbox-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(self.read_region(cx)),
            )
    }

    fn keyboard(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        // Text input owns every keystroke while focused, including IME composition.
        if self.search.read(cx).focus_handle(cx).is_focused(window) {
            return;
        }
        if event.keystroke.modifiers != Modifiers::default() {
            return;
        }
        self.state = match event.keystroke.key.as_str() {
            "j" => self.state.step(true),
            "k" => self.state.step(false),
            "escape" => self.state.close(),
            _ => return,
        };
        cx.notify();
    }
}

impl Render for InboxView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let wide = window.viewport_size().width >= px(720.);
        let very_wide = window.viewport_size().width >= px(1400.);
        let show_detail = self.state.selected_request().is_some();
        div()
            .id("inbox")
            .track_focus(&self.focus)
            .size_full()
            .flex()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .text_sm()
            .on_key_down(cx.listener(Self::keyboard))
            .when(wide || !show_detail, |el| {
                el.child(
                    div()
                        .debug_selector(|| "list-column".into())
                        .h_full()
                        .min_w_0()
                        .when(wide, |el| {
                            el.w(px(360.))
                                .flex_shrink_0()
                                .border_r_1()
                                .border_color(cx.theme().border)
                        })
                        .when(!wide, |el| el.flex_1())
                        .child(self.list(cx)),
                )
            })
            .when(wide || show_detail, |el| {
                el.child(self.detail(very_wide, cx))
            })
            .when(very_wide, |el| {
                el.child(
                    div()
                        .w(px(300.))
                        .h_full()
                        .flex_shrink_0()
                        .border_l_1()
                        .border_color(cx.theme().border)
                        .p_5()
                        .child(self.decision_placeholder()),
                )
            })
    }
}

fn kind_label(words: Words, kind: inbox_model::Kind) -> &'static str {
    match kind {
        inbox_model::Kind::Decision => words.decision(),
        inbox_model::Kind::Question => words.question(),
        inbox_model::Kind::Signature => words.signature(),
    }
}
