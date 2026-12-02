use gpui::{
    AnyElement, App, Div, FontWeight, Hsla, IntoElement, Pixels, Window, div, prelude::*, px,
};

/// An empty or failed read's message. The caller chooses what it means and supplies its action.
/// No network retry, filtering, account state or wording is owned by this composition.
#[derive(IntoElement)]
pub struct ReadMessage {
    title: AnyElement,
    description: Option<AnyElement>,
    leading: Option<AnyElement>,
    action: Option<AnyElement>,
}

impl ReadMessage {
    pub fn new(title: impl IntoElement) -> Self {
        Self {
            title: title.into_any_element(),
            description: None,
            leading: None,
            action: None,
        }
    }

    pub fn description(self, description: impl IntoElement) -> Self {
        Self {
            description: Some(description.into_any_element()),
            ..self
        }
    }

    pub fn leading(self, leading: impl IntoElement) -> Self {
        Self {
            leading: Some(leading.into_any_element()),
            ..self
        }
    }

    pub fn action(self, action: impl IntoElement) -> Self {
        Self {
            action: Some(action.into_any_element()),
            ..self
        }
    }
}

impl RenderOnce for ReadMessage {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .p_5()
            .flex()
            .flex_col()
            .gap_3()
            .children(self.leading)
            .child(div().font_weight(FontWeight::SEMIBOLD).child(self.title))
            .children(self.description)
            .children(self.action)
    }
}

/// A value-sized placeholder. Its color comes from the caller's theme.
pub fn skeleton_bar(width: Pixels, color: Hsla) -> Div {
    div().w(width).h(px(9.)).rounded_sm().bg(color)
}
