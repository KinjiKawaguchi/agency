use super::InboxView;
use gpui::{Div, SharedString, div, prelude::*};
use gpui_component::{ActiveTheme, Selectable, button::*, input::Input};
use inbox_model::{ReadState, Scope};
use std::collections::BTreeSet;

impl InboxView {
    pub(super) fn filter_bar(&self, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .gap_2()
                    .items_center()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .debug_selector(|| "search".into())
                            .child(Input::new(&self.search)),
                    )
                    .child(
                        Button::new("filters")
                            .label(self.words.filter())
                            .selected(self.filters_open)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.filters_open = !this.filters_open;
                                cx.notify();
                            })),
                    ),
            )
            .when(self.filters_open, |el| el.child(self.filter_choices(cx)))
            .child(self.conditions(cx))
            .child(self.result_count(cx))
    }

    /// Like the web, the count appears only while conditions narrow the list.
    fn result_count(&self, cx: &mut Context<Self>) -> Div {
        match &self.state.read {
            ReadState::Ready(rows) if self.state.filters.count() > 0 => {
                let shown = self.state.visible().len();
                div()
                    .debug_selector(|| "result-count".into())
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(if shown == 0 {
                        self.words.nothing_matches().to_owned()
                    } else {
                        self.words.results(shown, rows.len())
                    })
            }
            ReadState::Loading => div()
                .debug_selector(|| "loading-count".into())
                .child(super::read_region::bar(40.)),
            ReadState::Ready(_) | ReadState::Failed(_) => div(),
        }
    }

    fn filter_choices(&self, cx: &mut Context<Self>) -> Div {
        let ReadState::Ready(rows) = &self.state.read else {
            return div();
        };
        let scopes: BTreeSet<_> = rows
            .iter()
            .flat_map(|row| {
                [
                    Scope::Org(row.org.clone()),
                    Scope::Team(row.org.clone(), row.team.clone()),
                ]
            })
            .collect();
        let authors: BTreeSet<_> = rows.iter().map(|row| row.author.clone()).collect();
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(div().text_xs().child(self.words.places()))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_1()
                    .children(scopes.into_iter().map(|scope| self.scope_choice(scope, cx))),
            )
            .child(div().text_xs().child(self.words.froms()))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_1()
                    .children(authors.into_iter().map(|author| {
                        Button::new(SharedString::from(format!("author-{author}")))
                            .label(author.clone())
                            .selected(self.state.filters.authors.contains(&author))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.state = this
                                    .state
                                    .with_filters(this.state.filters.toggle_author(author.clone()));
                                cx.notify();
                            }))
                    })),
            )
    }

    fn scope_label(&self, scope: &Scope) -> String {
        match scope {
            Scope::Org(org) => self.words.org_all(org),
            Scope::Team(org, team) => format!("{org} / {team}"),
        }
    }

    fn scope_choice(&self, scope: Scope, cx: &mut Context<Self>) -> Button {
        Button::new(SharedString::from(format!("scope-{}", scope.label())))
            .label(self.scope_label(&scope))
            .selected(self.state.filters.scopes.contains(&scope))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.state = this
                    .state
                    .with_filters(this.state.filters.toggle_scope(scope.clone()));
                cx.notify();
            }))
    }

    fn conditions(&self, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .flex_wrap()
            .gap_1()
            .when(!self.state.filters.query.trim().is_empty(), |el| {
                el.child(
                    Button::new("remove-query")
                        .ghost()
                        .label(format!("{} ×", self.words.query(&self.state.filters.query)))
                        .tooltip(
                            self.words
                                .drop_condition(&self.words.query(&self.state.filters.query)),
                        )
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.search
                                .update(cx, |input, cx| input.set_value("", window, cx));
                        })),
                )
            })
            .children(self.state.filters.scopes.iter().cloned().map(|scope| {
                Button::new(SharedString::from(format!("remove-{}", scope.label())))
                    .ghost()
                    .label(format!("{} ×", self.scope_label(&scope)))
                    .tooltip(self.words.drop_condition(&self.scope_label(&scope)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.state = this
                            .state
                            .with_filters(this.state.filters.toggle_scope(scope.clone()));
                        cx.notify();
                    }))
            }))
            .children(self.state.filters.authors.iter().cloned().map(|author| {
                Button::new(SharedString::from(format!("remove-{author}")))
                    .ghost()
                    .label(format!("{author} ×"))
                    .tooltip(self.words.drop_condition(&author))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.state = this
                            .state
                            .with_filters(this.state.filters.toggle_author(author.clone()));
                        cx.notify();
                    }))
            }))
            .when(self.state.filters.count() >= 2, |el| {
                el.child(
                    Button::new("clear-all")
                        .ghost()
                        .label(self.words.clear())
                        .on_click(
                            cx.listener(|this, _, window, cx| this.clear_filters(window, cx)),
                        ),
                )
            })
    }
}
