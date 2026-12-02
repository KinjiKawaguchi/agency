use gpui::{AnyElement, App, IntoElement, Window, div, prelude::*};

/// Search and filter controls followed by caller-owned choices, conditions and summary.
/// The caller retains input entities, focus, filter state, wording and action handlers.
#[derive(IntoElement)]
pub struct FilterBar {
    search: AnyElement,
    trigger: AnyElement,
    choices: Option<AnyElement>,
    conditions: Option<AnyElement>,
    summary: Option<AnyElement>,
}

impl FilterBar {
    pub fn new(search: impl IntoElement, trigger: impl IntoElement) -> Self {
        Self {
            search: search.into_any_element(),
            trigger: trigger.into_any_element(),
            choices: None,
            conditions: None,
            summary: None,
        }
    }

    pub fn choices(self, choices: impl IntoElement) -> Self {
        Self {
            choices: Some(choices.into_any_element()),
            ..self
        }
    }

    pub fn conditions(self, conditions: impl IntoElement) -> Self {
        Self {
            conditions: Some(conditions.into_any_element()),
            ..self
        }
    }

    pub fn summary(self, summary: impl IntoElement) -> Self {
        Self {
            summary: Some(summary.into_any_element()),
            ..self
        }
    }
}

impl RenderOnce for FilterBar {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .gap_2()
                    .items_center()
                    .child(div().flex_1().min_w_0().child(self.search))
                    .child(self.trigger),
            )
            .children(self.choices)
            .children(self.conditions)
            .children(self.summary)
    }
}
