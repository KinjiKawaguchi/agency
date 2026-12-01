use super::InboxView;
use gpui::{App, Div, FontWeight, HighlightStyle, SharedString, StyledText, div, prelude::*};
use gpui_component::{ActiveTheme, button::*, list::ListItem};
use inbox_model::{Kind, Request, highlights, matching_excerpt};

pub(super) fn marked(text: String, query: &str, cx: &App) -> StyledText {
    let spans = highlights(&text, query)
        .into_iter()
        .map(|range| {
            (
                range,
                HighlightStyle {
                    background_color: Some(cx.theme().accent),
                    font_weight: Some(FontWeight::BOLD),
                    ..Default::default()
                },
            )
        })
        .collect::<Vec<_>>();
    StyledText::new(text).with_highlights(spans)
}

impl InboxView {
    pub(super) fn grouped_list(&self, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .flex_col()
            .gap_3()
            .p_3()
            .children(Kind::ALL.map(|kind| {
                let rows: Vec<_> = self
                    .state
                    .visible()
                    .into_iter()
                    .filter(|row| row.kind == kind)
                    .collect();
                let expanded = self.state.expanded(kind);
                let count = rows.len();
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .debug_selector(move || {
                                format!(
                                    "group-{}-{}-{count}",
                                    kind.key(),
                                    if expanded { "expanded" } else { "collapsed" }
                                )
                            })
                            .child(
                                Button::new(kind.key())
                                    .ghost()
                                    .w_full()
                                    .label(format!(
                                        "{} {}   {}",
                                        if expanded { "▾" } else { "▸" },
                                        super::kind_label(self.words, kind),
                                        rows.len()
                                    ))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.state = this.state.toggle_group(kind);
                                        cx.notify();
                                    })),
                            ),
                    )
                    .when(expanded, |el| {
                        el.children(rows.into_iter().map(|row| self.request_row(row, cx)))
                    })
            }))
    }

    fn row_content(&self, row: &Request, cx: &App) -> Div {
        let query = &self.state.filters.query;
        let id = row.id.clone();
        div()
            .debug_selector(move || format!("row-content-{id}"))
            .flex()
            .flex_col()
            .gap_2()
            .w_full()
            .min_w_0()
            .text_left()
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(marked(
                        format!("{} / {} · {}", row.org, row.team, row.author),
                        query,
                        cx,
                    )),
            )
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .whitespace_normal()
                    .child(marked(row.title.clone(), query, cx)),
            )
            .child(
                div()
                    .text_xs()
                    .whitespace_normal()
                    .text_color(cx.theme().muted_foreground)
                    .child(marked(matching_excerpt(row, query), query, cx)),
            )
            .child(self.reply_status(row))
    }

    fn reply_status(&self, row: &Request) -> Div {
        let id = row.id.clone();
        let acknowledged = !self.state.has_new_reply(row);
        div()
            .when(acknowledged, |el| {
                el.debug_selector(move || format!("acknowledged-{id}"))
            })
            .flex()
            .gap_3()
            .text_xs()
            .child(self.words.posts(row.posts.len() + 1))
            .when(self.state.has_new_reply(row), |el| {
                let id = row.id.clone();
                el.child(
                    div()
                        .debug_selector(move || format!("new-reply-{id}"))
                        .font_weight(FontWeight::SEMIBOLD)
                        // The fictional marker represents one new reply.
                        .child(self.words.new_replies(1)),
                )
            })
    }

    fn request_row(&self, row: &Request, cx: &mut Context<Self>) -> Div {
        let id = row.id.clone();
        let selector = id.clone();
        let content = self.row_content(row, cx);
        div().debug_selector(move || selector).child(
            ListItem::new(SharedString::from(id.clone()))
                .selected(self.state.selected.as_ref() == Some(&id))
                .w_full()
                .h_auto()
                .p_3()
                .rounded_md()
                .text_sm()
                .child(content)
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.state = this.state.open(&id);
                    window.focus(&this.focus);
                    cx.notify();
                })),
        )
    }
}
