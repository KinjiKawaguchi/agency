//! The groups and their rows. Identity is the scoped key; labels are only shown.
use super::{InboxView, body::group_label};
use desktop_inbox::{Excerpt, Group, ItemKey, Row, highlights};
use gpui::{App, Div, FontWeight, HighlightStyle, SharedString, StyledText, div, prelude::*};
use gpui_component::{ActiveTheme, button::*, list::ListItem};

/// A stable element id for a row: its scoped key, never its labels.
pub(super) fn row_id(key: &ItemKey) -> String {
    let org = key.org();
    match key {
        ItemKey::Request { team, request } => format!(
            "row-{}-{}-{}-{}-{request}",
            org.account.origin(),
            org.account.id(),
            org.org,
            team.team
        ),
        ItemKey::RootChange { change, .. } => format!(
            "row-{}-{}-{}--{change}",
            org.account.origin(),
            org.account.id(),
            org.org
        ),
    }
}

fn marked(text: String, query: &str, cx: &App) -> StyledText {
    let spans: Vec<_> = highlights(&text, query)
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
        .collect();
    StyledText::new(text).with_highlights(spans)
}

fn excerpt_text(excerpt: Excerpt) -> String {
    format!(
        "{}{}{}",
        if excerpt.cut_before { "…" } else { "" },
        excerpt.text,
        if excerpt.cut_after { "…" } else { "" }
    )
}

impl InboxView {
    /// The groups of the rows shown. A group's count is drawn only when every team was read (`counted`): with a
    /// team that failed it would count only part of the group.
    pub(super) fn groups(&self, rows: &[&Row], counted: bool, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .flex_col()
            .gap_3()
            .p_3()
            .children(Group::ALL.into_iter().filter_map(|group| {
                let rows: Vec<&Row> = rows
                    .iter()
                    .copied()
                    .filter(|row| row.group == group)
                    .collect();
                (!rows.is_empty()).then(|| self.group(group, &rows, counted, cx))
            }))
    }

    fn group(&self, group: Group, rows: &[&Row], counted: bool, cx: &mut Context<Self>) -> Div {
        let expanded = self.inbox.expanded(group);
        let count = if counted {
            rows.len().to_string()
        } else {
            String::new()
        };
        let shown = count.clone();
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(
                // A row of its own, so the heading keeps its width at the start of the line, where the loading state puts it.
                div()
                    .flex()
                    .debug_selector(move || {
                        format!(
                            "group-{group:?}-{}-{}",
                            if expanded { "expanded" } else { "folded" },
                            if count.is_empty() {
                                "uncounted"
                            } else {
                                &count
                            }
                        )
                    })
                    .child(
                        Button::new(SharedString::from(format!("group-{group:?}")))
                            .ghost()
                            .label(
                                format!(
                                    "{} {}   {shown}",
                                    if expanded { "▾" } else { "▸" },
                                    group_label(self.words, group),
                                )
                                .trim_end()
                                .to_owned(),
                            )
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.inbox = this.inbox.toggle_group(group);
                                cx.notify();
                            })),
                    ),
            )
            .when(expanded, |el| {
                el.children(rows.iter().map(|row| self.row(row, cx)))
            })
    }

    fn row(&self, row: &Row, cx: &mut Context<Self>) -> Div {
        let id = row_id(&row.key);
        let selector = id.clone();
        let key = row.key.clone();
        let selected = self
            .inbox
            .selected()
            .is_some_and(|open| open.key == row.key);
        div()
            .debug_selector(move || selector)
            // The open item's row is where the focus goes back to from the item.
            .when(selected, |el| el.track_focus(&self.row_focus))
            .child(
                ListItem::new(SharedString::from(id))
                    .selected(selected)
                    .w_full()
                    .h_auto()
                    .p_3()
                    .rounded_md()
                    .text_sm()
                    .child(self.row_content(row, cx))
                    .on_click(
                        cx.listener(move |this, _, window, cx| this.open_item(&key, window, cx)),
                    ),
            )
    }

    fn row_content(&self, row: &Row, cx: &App) -> Div {
        let query = self.inbox.filters().query();
        let place = match &row.team_label {
            Some(team) => format!("{} / {team}", row.org_label),
            None => row.org_label.clone(),
        };
        let meta = match &row.author_label {
            Some(author) => format!("{place} · {author}"),
            None => place,
        };
        let excerpt = self.inbox.filters().excerpt(row).map(excerpt_text);
        let id = row_id(&row.key);
        div()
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
                    .whitespace_normal()
                    .child(marked(meta, query, cx)),
            )
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .whitespace_normal()
                    .child(marked(row.title().to_owned(), query, cx)),
            )
            .when_some(excerpt, |el, excerpt| {
                el.child(
                    div()
                        .debug_selector({
                            let id = id.clone();
                            move || format!("excerpt-{id}")
                        })
                        .text_xs()
                        .whitespace_normal()
                        .text_color(cx.theme().muted_foreground)
                        .child(marked(excerpt, query, cx)),
                )
            })
            .child(self.reply_status(row, id))
    }

    /// Posts are counted only for requests; a new-reply mark counts what has not been opened.
    fn reply_status(&self, row: &Row, id: String) -> Div {
        let new_replies = self
            .inbox
            .new_reply_count(&row.key)
            .filter(|count| *count > 0);
        div()
            .flex()
            .gap_3()
            .text_xs()
            .when_some(row.post_count(), |el, posts| {
                el.child(self.words.posts(posts))
            })
            .when_some(new_replies, |el, count| {
                el.child(
                    div()
                        .debug_selector(move || format!("new-replies-{count}-{id}"))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(self.words.new_replies(count)),
                )
            })
    }
}
