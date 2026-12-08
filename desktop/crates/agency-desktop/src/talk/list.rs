//! The agents the account can talk to: the head with its search and teams, and a row for each agent.
use super::TalkView;
use desktop_client::talk::{Agent, ConversationList};
use desktop_components::{FilterBar, Prose};
use desktop_talk::{
    AgentFilter, Place, filter_agents, last_line, state_words, summary, team_choices, unread_badge,
};
use desktop_words::integer;
use gpui::{AnyElement, Div, FontWeight, SharedString, Stateful, div, prelude::*};
use gpui_component::{ActiveTheme, Selectable, button::*, input::Input};

fn system_millis() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| {
            i64::try_from(since.as_millis()).unwrap_or(i64::MAX)
        })
}

impl TalkView {
    pub(super) fn list(&self, list: &ConversationList, cx: &mut Context<Self>) -> Div {
        let shown = filter_agents(&list.agents, &self.filter, &list.agents);
        div()
            .flex()
            .flex_col()
            .gap_3()
            .p_3()
            .when(!list.unavailable.is_empty(), |page| {
                page.child(self.missing(list, cx))
            })
            .when(list.agents.is_empty(), |page| {
                // "No agent takes messages" is said only when every team was read: a team that could not be is not
                // one with no agent.
                page.when(list.unavailable.is_empty(), |page| {
                    page.child(self.nothing("talk-empty", self.words.talk_empty(), cx))
                })
            })
            .when(!list.agents.is_empty(), |page| {
                page.child(self.head(list, &shown, cx))
                    .child(self.rows(&shown, cx))
            })
    }

    fn nothing(&self, selector: &'static str, text: &'static str, cx: &Context<Self>) -> Div {
        div()
            .debug_selector(move || selector.into())
            .text_color(cx.theme().muted_foreground)
            .child(Prose::new(text))
    }

    /// The teams the node could not read: their agents are not in the list, and the page says so.
    fn missing(&self, list: &ConversationList, cx: &Context<Self>) -> Div {
        div()
            .debug_selector(|| "talk-missing".into())
            .p_2()
            .border_1()
            .border_color(cx.theme().border)
            .rounded_lg()
            .child(self.words.talk_teams_missing())
            .children(list.unavailable.iter().map(|team| {
                div().child(Prose::new(self.words.talk_missing(&team.org, &team.team)))
            }))
    }

    fn head(&self, list: &ConversationList, shown: &[&Agent], cx: &mut Context<Self>) -> FilterBar {
        FilterBar::new(
            div()
                .debug_selector(|| "talk-search".into())
                .child(Input::new(&self.search)),
            Button::new("talk-teams")
                .debug_selector(|| "talk-teams-trigger".into())
                .label(self.words.talk_teams())
                .selected(self.is_choosing)
                .on_click(cx.listener(|this, _, _, cx| {
                    this.is_choosing = !this.is_choosing;
                    cx.notify();
                })),
        )
        .when(self.is_choosing, |bar| bar.choices(self.choices(list, cx)))
        .conditions(self.conditions(list, cx))
        .summary(self.summary(list, shown, cx))
    }

    /// What is counted: the agents and the conversations waiting for a reply, those the filter leaves, and the replies
    /// the node says are new, only when it gave every count.
    fn summary(&self, list: &ConversationList, shown: &[&Agent], cx: &Context<Self>) -> Div {
        let counted = summary(self.words, list, shown);
        div()
            .debug_selector(|| "talk-counts".into())
            .flex()
            .flex_wrap()
            .gap_3()
            .text_xs()
            .text_color(cx.theme().muted_foreground)
            .child(counted.agents)
            .when_some(counted.new_replies, |el, said| {
                el.child(
                    div()
                        .debug_selector(|| "talk-unread-total".into())
                        .child(said),
                )
            })
            .child(counted.waiting)
    }

    fn choices(&self, list: &ConversationList, cx: &mut Context<Self>) -> Div {
        div()
            .debug_selector(|| "talk-choices".into())
            .flex()
            .flex_wrap()
            .gap_1()
            .children(
                team_choices(&list.agents)
                    .into_iter()
                    .enumerate()
                    .map(|(index, choice)| {
                        let key = choice.key.clone();
                        Button::new(SharedString::from(format!("talk-team-{index}")))
                            .debug_selector(move || format!("talk-team-{index}"))
                            .label(choice.label)
                            .selected(self.filter.teams.contains(&choice.key))
                            .on_click(cx.listener(move |this, _, _, cx| this.toggle_team(&key, cx)))
                    }),
            )
    }

    fn conditions(&self, list: &ConversationList, cx: &mut Context<Self>) -> Div {
        let query = self.filter.query.trim().to_owned();
        let chosen: Vec<_> = team_choices(&list.agents)
            .into_iter()
            .filter(|choice| self.filter.teams.contains(&choice.key))
            .collect();
        div()
            .debug_selector(|| "talk-conditions".into())
            .flex()
            .flex_wrap()
            .gap_1()
            .when(!query.is_empty(), |el| {
                el.child(
                    Button::new("talk-remove-query")
                        .debug_selector(|| "talk-remove-query".into())
                        .ghost()
                        .label(format!("{} ×", self.words.talk_query(&query)))
                        .tooltip(self.words.talk_remove_query(&query))
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.search
                                .update(cx, |input, cx| input.set_value("", window, cx));
                        })),
                )
            })
            .children(chosen.into_iter().enumerate().map(|(index, choice)| {
                let key = choice.key.clone();
                Button::new(SharedString::from(format!("talk-remove-team-{index}")))
                    .debug_selector(move || format!("talk-remove-team-{index}"))
                    .ghost()
                    .label(format!("{} ×", choice.label))
                    .tooltip(self.words.talk_remove_team(&choice.label))
                    .on_click(cx.listener(move |this, _, _, cx| this.toggle_team(&key, cx)))
            }))
    }

    fn toggle_team(&mut self, key: &str, cx: &mut Context<Self>) {
        let mut teams = self.filter.teams.clone();
        if !teams.remove(key) {
            teams.insert(key.to_owned());
        }
        self.filter = AgentFilter {
            teams,
            ..self.filter.clone()
        };
        cx.notify();
    }

    fn rows(&self, shown: &[&Agent], cx: &mut Context<Self>) -> AnyElement {
        if shown.is_empty() {
            return self
                .nothing("talk-no-match", self.words.talk_no_match(), cx)
                .into_any_element();
        }
        let now = system_millis();
        div()
            .debug_selector(|| "talk-rows".into())
            .flex()
            .flex_col()
            .children(
                shown
                    .iter()
                    .enumerate()
                    .map(|(index, agent)| self.row(index, agent, now, cx)),
            )
            .into_any_element()
    }

    fn row(&self, index: usize, agent: &Agent, now: i64, cx: &Context<Self>) -> Stateful<Div> {
        let words = self.words;
        let place = Place::of(agent);
        let label = agent.label.clone();
        let last = last_line(agent, words, now);
        let muted = cx.theme().muted_foreground;
        div()
            .id(("talk-row", index))
            .debug_selector(move || format!("talk-row-{index}"))
            .cursor_pointer()
            .on_click(cx.listener(move |this, _, window, cx| {
                this.open_conversation(place.clone(), label.clone(), window, cx);
            }))
            .flex()
            .flex_col()
            .gap_1()
            .py_2()
            .border_b_1()
            .border_color(cx.theme().border)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(Prose::new(agent.label.clone())),
                    )
                    .when_some(state_words(agent.state, words), |el, state| {
                        el.child(
                            div()
                                .debug_selector(move || format!("talk-row-{index}-state"))
                                .text_xs()
                                .text_color(muted)
                                .child(state),
                        )
                    })
                    .when(agent.is_awaiting_reply, |el| {
                        el.child(
                            div()
                                .debug_selector(move || format!("talk-row-{index}-awaiting"))
                                .text_xs()
                                .text_color(muted)
                                .child(words.talk_awaiting_reply()),
                        )
                    })
                    .when_some(unread_badge(agent), |el, count| {
                        el.child(
                            div()
                                .debug_selector(move || format!("talk-row-{index}-unread"))
                                .px_1()
                                .rounded_full()
                                .bg(cx.theme().primary)
                                .text_color(cx.theme().primary_foreground)
                                .text_xs()
                                .child(integer(count.try_into().unwrap_or(usize::MAX))),
                        )
                    }),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(muted)
                    .child(Prose::new(words.talk_team(&agent.team_label))),
            )
            .child(match last {
                Some(last) => div()
                    .debug_selector(move || format!("talk-row-{index}-last"))
                    .text_xs()
                    .text_color(muted)
                    .child(last.said)
                    .when_some(last.text, |el, text| {
                        el.child(
                            div()
                                .debug_selector(move || format!("talk-row-{index}-last-text"))
                                .child(Prose::new(text.to_owned())),
                        )
                    }),
                None => div()
                    .debug_selector(move || format!("talk-row-{index}-nothing"))
                    .text_xs()
                    .text_color(muted)
                    .child(words.talk_no_conversation()),
            })
    }
}
