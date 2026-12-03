//! Search, place and author conditions. Choices are scoped keys; their labels are only shown, so two
//! teams or authors with the same label stay two choices.
use super::{InboxView, body::bar};
use desktop_components::FilterBar;
use desktop_inbox::{AuthorKey, List, Row, Scope};
use gpui::{Div, SharedString, div, prelude::*};
use gpui_component::{ActiveTheme, Selectable, button::*, input::Input};
use std::collections::BTreeMap;

fn scope_labels(rows: &[Row]) -> BTreeMap<Scope, String> {
    rows.iter()
        .flat_map(|row| {
            let org = (Scope::Org(row.key.org().clone()), row.org_label.clone());
            let team = row.key.team().map(|team| {
                let label = row.team_label.as_deref().unwrap_or(team.team.as_str());
                (
                    Scope::Team(team.clone()),
                    format!("{} / {label}", row.org_label),
                )
            });
            [Some(org), team].into_iter().flatten()
        })
        .collect()
}

fn author_labels(rows: &[Row]) -> BTreeMap<AuthorKey, String> {
    rows.iter()
        .filter_map(|row| {
            let author = row.author.clone()?;
            let label = row
                .author_label
                .clone()
                .unwrap_or_else(|| author.participant.clone());
            Some((author, label))
        })
        .collect()
}

fn scope_id(scope: &Scope) -> String {
    match scope {
        Scope::Org(org) => format!("{}-{}-{}", org.account.origin(), org.account.id(), org.org),
        Scope::Team(team) => format!(
            "{}-{}-{}-{}",
            team.org.account.origin(),
            team.org.account.id(),
            team.org.org,
            team.team
        ),
    }
}

fn author_id(author: &AuthorKey) -> String {
    format!(
        "{}-{}",
        scope_id(&Scope::Team(author.team.clone())),
        author.participant
    )
}

impl InboxView {
    pub(super) fn filter_bar(&self, cx: &mut Context<Self>) -> FilterBar {
        FilterBar::new(
            div()
                .debug_selector(|| "inbox-search".into())
                .child(Input::new(&self.search)),
            Button::new("inbox-filters")
                .debug_selector(|| "inbox-filter-trigger".into())
                .label(self.words.filter())
                .selected(self.filters_open)
                .on_click(cx.listener(|this, _, _, cx| {
                    this.filters_open = !this.filters_open;
                    cx.notify();
                })),
        )
        .when(self.filters_open, |bar| bar.choices(self.choices(cx)))
        .conditions(self.conditions(cx))
        .summary(self.result_count(cx))
    }

    /// Like the web, the count shows only while conditions narrow a complete list.
    fn result_count(&self, cx: &mut Context<Self>) -> Div {
        let all = self.inbox.data().map(|data| data.rows().len());
        match (self.inbox.list(), all) {
            (
                List::Read {
                    rows,
                    summary: Some(_),
                    ..
                },
                Some(all),
            ) if self.inbox.filters().count() > 0 => div()
                .debug_selector(|| "inbox-result-count".into())
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child(if rows.is_empty() {
                    self.words.nothing_matches().to_owned()
                } else {
                    self.words.results(rows.len(), all)
                }),
            (List::Loading, _) => div().child(bar(40., cx)),
            _ => div(),
        }
    }

    fn choices(&self, cx: &mut Context<Self>) -> Div {
        let rows = self.inbox.data().map_or(&[][..], |data| data.rows());
        let filters = self.inbox.filters();
        div()
            .debug_selector(|| "inbox-choices".into())
            .flex()
            .flex_col()
            .gap_2()
            .child(div().text_xs().child(self.words.places()))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_1()
                    .children(scope_labels(rows).into_iter().map(|(scope, label)| {
                        let shown = match &scope {
                            Scope::Org(_) => self.words.org_all(&label),
                            Scope::Team(_) => label,
                        };
                        Button::new(SharedString::from(format!("scope-{}", scope_id(&scope))))
                            .label(shown)
                            .selected(filters.scopes().contains(&scope))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.inbox = this
                                    .inbox
                                    .with_filters(this.inbox.filters().toggle_scope(scope.clone()));
                                cx.notify();
                            }))
                    })),
            )
            .child(div().text_xs().child(self.words.froms()))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_1()
                    .children(author_labels(rows).into_iter().map(|(author, label)| {
                        Button::new(SharedString::from(format!("author-{}", author_id(&author))))
                            .label(label)
                            .selected(filters.authors().contains(&author))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.inbox = this.inbox.with_filters(
                                    this.inbox.filters().toggle_author(author.clone()),
                                );
                                cx.notify();
                            }))
                    })),
            )
    }

    fn conditions(&self, cx: &mut Context<Self>) -> Div {
        let rows = self.inbox.data().map_or(&[][..], |data| data.rows());
        let scopes = scope_labels(rows);
        let authors = author_labels(rows);
        let filters = self.inbox.filters();
        let query = filters.query().trim().to_owned();
        div()
            .debug_selector(|| "inbox-conditions".into())
            .flex()
            .flex_wrap()
            .gap_1()
            .when(!query.is_empty(), |el| {
                let shown = self.words.query(&query);
                el.child(
                    Button::new("inbox-remove-query")
                        .debug_selector(|| "inbox-remove-query".into())
                        .ghost()
                        .label(format!("{shown} ×"))
                        .tooltip(self.words.drop_condition(&shown))
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.search
                                .update(cx, |input, cx| input.set_value("", window, cx));
                            this.inbox =
                                this.inbox.with_filters(this.inbox.filters().with_query(""));
                            cx.notify();
                        })),
                )
            })
            .children(filters.scopes().iter().cloned().map(|scope| {
                let label = scopes.get(&scope).cloned().unwrap_or_default();
                Button::new(SharedString::from(format!(
                    "remove-scope-{}",
                    scope_id(&scope)
                )))
                .debug_selector({
                    let id = scope_id(&scope);
                    move || format!("inbox-remove-scope-{id}")
                })
                .ghost()
                .label(format!("{label} ×"))
                .tooltip(self.words.drop_condition(&label))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.inbox = this
                        .inbox
                        .with_filters(this.inbox.filters().toggle_scope(scope.clone()));
                    cx.notify();
                }))
            }))
            .children(filters.authors().iter().cloned().map(|author| {
                let label = authors.get(&author).cloned().unwrap_or_default();
                Button::new(SharedString::from(format!(
                    "remove-author-{}",
                    author_id(&author)
                )))
                .ghost()
                .label(format!("{label} ×"))
                .tooltip(self.words.drop_condition(&label))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.inbox = this
                        .inbox
                        .with_filters(this.inbox.filters().toggle_author(author.clone()));
                    cx.notify();
                }))
            }))
            .when(filters.count() >= 2, |el| {
                el.child(
                    Button::new("inbox-clear-all")
                        .debug_selector(|| "inbox-clear-all".into())
                        .ghost()
                        .label(self.words.clear())
                        .on_click(
                            cx.listener(|this, _, window, cx| this.clear_filters(window, cx)),
                        ),
                )
            })
    }
}
