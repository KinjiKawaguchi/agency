use super::InboxView;
use gpui::{Div, FontWeight, div, prelude::*};
use gpui_component::{ActiveTheme, button::*};
use inbox_model::{Request, Scope};

impl InboxView {
    pub(super) fn decision_placeholder(&self) -> Div {
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Decide or comment"),
            )
            .child("Decision controls are outside this prototype.")
    }

    pub(super) fn detail(&self, very_wide: bool, cx: &mut Context<Self>) -> Div {
        let panel = div().flex_1().min_w_0().h_full().flex().flex_col().child(
            div()
                .p_3()
                .border_b_1()
                .border_color(cx.theme().border)
                .child(
                    Button::new("close")
                        .ghost()
                        .label("Back to requests")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.state = this.state.close();
                            cx.notify();
                        })),
                ),
        );
        let Some(row) = self.state.selected_request() else {
            return panel.child(
                div()
                    .p_6()
                    .text_color(cx.theme().muted_foreground)
                    .child("Choose a request to read it."),
            );
        };
        panel.child(
            div()
                .id("detail-scroll")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .p_6()
                .child(self.detail_content(row, very_wide, cx)),
        )
    }

    fn detail_content(&self, row: &Request, very_wide: bool, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .flex_col()
            .gap_5()
            .child(self.team_filter(row, cx))
            .child(
                div()
                    .text_2xl()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(row.title.clone()),
            )
            .when(!very_wide, |el| el.child(self.decision_placeholder()))
            .children(row.posts.iter().rev().take(6).map(|post| {
                div()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .pb_4()
                    .child(
                        div()
                            .text_xs()
                            .mb_2()
                            .child(format!("{} replied", row.author)),
                    )
                    .child(post.clone())
            }))
            .child(
                div()
                    .text_sm()
                    .child(format!("First post · {}", row.author)),
            )
            .child(row.body.clone())
    }

    fn team_filter(&self, row: &Request, cx: &mut Context<Self>) -> Button {
        let scope = Scope::Team(row.org.clone(), row.team.clone());
        Button::new("team-filter")
            .ghost()
            .label(scope.label())
            .on_click(cx.listener(move |this, _, _, cx| {
                this.state = this
                    .state
                    .with_filters(this.state.filters.toggle_scope(scope.clone()));
                cx.notify();
            }))
    }
}
