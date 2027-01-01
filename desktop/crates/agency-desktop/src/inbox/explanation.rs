//! A request's explanation, drawn as the web draws it (`web/src/entities/explanation/ui/ExplanationView.tsx`,
//! `PartViews.tsx` and `MockFrame.tsx`): the author's own text in the app's plain text styles, never a control and
//! never in the app's own alert or confirmation looks. A caution is told as the author's. The web addresses in the
//! author's free text are links, only through `linked_text` (agency#2307); the labels of a change and of bars, a page
//! and a mock have none.
use super::InboxView;
use super::linked_text::linked_text;
use desktop_components::Prose;
use desktop_inbox::{Background, Bar, Check, DeltaRow, Effect, Explanation, Part, wide_flags};
use gpui::{Div, FontWeight, SharedString, div, prelude::*, px, relative};
use gpui_component::ActiveTheme;

/// The narrowest a small part is drawn (the web's 270 px column): two stand side by side only where both fit.
const SMALL_PART: gpui::Pixels = px(270.);

/// The narrowest a table's column of values is drawn (the web's 6em), so that a wide table scrolls.
const TABLE_COLUMN: gpui::Pixels = px(96.);

/// The width of a bar's label (the web's 7.5em at most).
const BAR_LABEL: gpui::Pixels = px(120.);

/// The name of a part's kind in its selector.
fn kind(part: &Part) -> &'static str {
    match part {
        Part::Text { .. } => "text",
        Part::Delta { .. } => "delta",
        Part::Table { .. } => "table",
        Part::Bars { .. } => "bars",
        Part::Checklist { .. } => "checklist",
        Part::Mock { .. } => "mock",
        Part::Caution { .. } => "caution",
        Part::Source { .. } => "source",
    }
}

/// An author's text, its lines kept, with no link: what a page or a mock says.
fn plain_text(text: &str) -> Div {
    div().whitespace_normal().child(Prose::new(text.to_owned()))
}

impl InboxView {
    /// The body of the first post: the summary, what the page says, the background and the parts, in the order
    /// the author gave them.
    pub(super) fn explanation(
        &self,
        explanation: &Explanation,
        author: &str,
        cx: &Context<Self>,
    ) -> Div {
        let wide = wide_flags(&explanation.parts);
        div()
            .debug_selector(|| "inbox-explanation".into())
            .flex()
            .flex_col()
            .gap_3()
            .when_some(explanation.summary.as_ref(), |el, summary| {
                el.child(
                    linked_text("inbox-exp-summary", summary, cx.theme().link)
                        .debug_selector(|| "inbox-exp-summary".into())
                        .text_base()
                        .font_weight(FontWeight::SEMIBOLD),
                )
            })
            .when_some(explanation.page.as_deref(), |el, fallback| {
                el.child(self.page(fallback, author, cx))
            })
            .when_some(
                self.background(&explanation.background, cx),
                |el, background| el.child(background),
            )
            .when(!explanation.parts.is_empty(), |el| {
                el.child(div().flex().flex_wrap().gap_3().children(
                    explanation.parts.iter().zip(wide).enumerate().map(
                        |(index, (part, is_wide))| self.part(index, part, is_wide, author, cx),
                    ),
                ))
            })
    }

    /// The heading of a part or of the background, in the muted small bold of the web's `inbox-exp-title`.
    fn exp_title(title: impl Into<SharedString>, cx: &Context<Self>) -> Div {
        div()
            .text_sm()
            .font_weight(FontWeight::BOLD)
            .text_color(cx.theme().muted_foreground)
            .child(Prose::new(title))
    }

    /// A heading over the author's text, as the background's rows and terms are drawn.
    fn entry(heading: Div, body: Div) -> Div {
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(heading.text_sm().font_weight(FontWeight::SEMIBOLD))
            .child(body)
    }

    /// The author's title of a part, in the look of `exp_title`, with its links.
    fn part_title(id: String, title: &str, cx: &Context<Self>) -> Div {
        linked_text(id, title, cx.theme().link)
            .text_sm()
            .font_weight(FontWeight::BOLD)
            .text_color(cx.theme().muted_foreground)
    }

    /// What it is about, why now, if nobody decides and the words used, or nothing when none is given.
    fn background(&self, background: &Background, cx: &Context<Self>) -> Option<Div> {
        let (muted, link) = (cx.theme().muted_foreground, cx.theme().link);
        let rows: Vec<Div> = [
            (self.words.about(), &background.about),
            (self.words.why_now(), &background.why_now),
            (
                self.words.if_nobody_decides(),
                &background.if_nobody_decides,
            ),
        ]
        .into_iter()
        .enumerate()
        .filter_map(|(row, (heading, body))| {
            let body = linked_text(
                format!("inbox-exp-background-{row}"),
                body.as_deref()?,
                link,
            );
            Some(Self::entry(
                div().text_color(muted).child(Prose::new(heading)),
                body,
            ))
        })
        .collect();
        if rows.is_empty() && background.terms.is_empty() {
            return None;
        }
        let terms = (!background.terms.is_empty()).then(|| {
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(Self::exp_title(self.words.terms(), cx))
                .children(background.terms.iter().enumerate().map(|(term, entry)| {
                    Self::entry(
                        linked_text(format!("inbox-exp-term-{term}"), &entry.term, link),
                        linked_text(format!("inbox-exp-meaning-{term}"), &entry.meaning, link),
                    )
                }))
        });
        Some(
            div()
                .debug_selector(|| "inbox-exp-background".into())
                .flex()
                .flex_col()
                .gap_2()
                .pt_3()
                .border_t_1()
                .border_color(cx.theme().border)
                .child(Self::exp_title(self.words.background(), cx))
                .children(rows)
                .children(terms),
        )
    }

    /// One part: across the whole width when it is wide, else a small part that shares a row where two fit.
    fn part(
        &self,
        index: usize,
        part: &Part,
        is_wide: bool,
        author: &str,
        cx: &Context<Self>,
    ) -> Div {
        let selector = format!("inbox-exp-{index}-{}", kind(part));
        let frame = div()
            .debug_selector(move || selector)
            .flex()
            .flex_col()
            .gap_2()
            .pt_3()
            .border_t_1()
            .border_color(cx.theme().border);
        let frame = if is_wide {
            frame.w_full()
        } else {
            frame.flex_grow().flex_basis(SMALL_PART)
        };
        let title = |title: &Option<String>| {
            title
                .as_deref()
                .map(|title| Self::part_title(format!("inbox-exp-{index}-title"), title, cx))
        };
        let link = cx.theme().link;
        match part {
            Part::Text {
                title: heading,
                text: body,
            } => frame.children(title(heading)).child(linked_text(
                format!("inbox-exp-{index}-text"),
                body,
                link,
            )),
            Part::Delta {
                title: heading,
                rows,
            } => frame
                .children(title(heading))
                .children(rows.iter().map(|row| Self::delta_row(row, cx))),
            Part::Table { title: heading, .. } => frame
                .children(title(heading))
                .child(self.table(index, part, cx)),
            Part::Bars {
                title: heading,
                unit,
                items,
            } => frame.children(title(heading)).children(
                items
                    .iter()
                    .enumerate()
                    .map(|(position, bar)| Self::bar((index, position), bar, unit.as_deref(), cx)),
            ),
            Part::Checklist {
                title: heading,
                items,
            } => frame.children(title(heading)).children(
                items
                    .iter()
                    .enumerate()
                    .map(|(position, item)| self.check((index, position), item, cx)),
            ),
            Part::Mock {
                title: heading,
                fallback,
            } => self.mock(index, frame, heading.as_deref(), fallback, author, cx),
            Part::Caution { text: body } => frame
                .child(Self::exp_title(self.words.caution(author), cx))
                .child(linked_text(
                    format!("inbox-exp-{index}-caution"),
                    body,
                    link,
                )),
            Part::Source { text: body } => frame.child(self.source(index, body, cx)),
        }
    }

    /// Cells in rows under columns, scrolled sideways when they do not fit; the column the author recommends is
    /// marked, and its heading says it is the author's pick.
    fn table(&self, index: usize, part: &Part, cx: &Context<Self>) -> gpui::Stateful<Div> {
        let Part::Table {
            columns,
            rows,
            recommended,
            ..
        } = part
        else {
            unreachable!("a table's part is a table")
        };
        let muted = cx.theme().muted_foreground;
        let cell = |column: usize| {
            let cell = div()
                .flex_1()
                .min_w(if column == 0 { px(0.) } else { TABLE_COLUMN })
                .px_2()
                .py_1()
                .whitespace_normal();
            if Some(column) == *recommended {
                cell.bg(cx.theme().accent)
            } else {
                cell
            }
        };
        let head = div()
            .flex()
            .children(columns.iter().enumerate().map(|(column, name)| {
                let is_claim = Some(column) == *recommended;
                cell(column)
                    .debug_selector(move || format!("inbox-exp-{index}-column-{column}"))
                    .flex()
                    .flex_col()
                    .text_color(if is_claim {
                        cx.theme().foreground
                    } else {
                        muted
                    })
                    .when(is_claim, |el| el.font_weight(FontWeight::BOLD))
                    .child(linked_text(
                        format!("inbox-exp-{index}-column-name-{column}"),
                        name,
                        cx.theme().link,
                    ))
                    .when(is_claim, |el| {
                        el.child(
                            div()
                                .debug_selector(move || format!("inbox-exp-{index}-pick"))
                                .text_xs()
                                .font_weight(FontWeight::NORMAL)
                                .text_color(muted)
                                .child(self.words.recommended()),
                        )
                    })
            }));
        let body = rows.iter().enumerate().map(|(row_index, row)| {
            div()
                .flex()
                .border_t_1()
                .border_color(cx.theme().border)
                .children(row.iter().enumerate().map(|(column, value)| {
                    cell(column)
                        .when(column == 0, |el| el.text_color(muted))
                        .child(linked_text(
                            format!("inbox-exp-{index}-cell-{row_index}-{column}"),
                            value,
                            cx.theme().link,
                        ))
                }))
        });
        div()
            .id(SharedString::from(format!("inbox-exp-table-{index}")))
            .overflow_x_scroll()
            .text_sm()
            .child(div().flex().flex_col().child(head).children(body))
    }

    /// The line that says an author's page or mock is not drawn here, before its words.
    fn not_drawn(note: &'static str, cx: &Context<Self>) -> Div {
        div()
            .text_color(cx.theme().muted_foreground)
            .whitespace_normal()
            .child(Prose::new(note))
    }

    /// The request's page, told in its words as the web tells one it could not draw: the app draws no HTML.
    fn page(&self, fallback: &str, author: &str, cx: &Context<Self>) -> Div {
        div()
            .debug_selector(|| "inbox-exp-page".into())
            .flex()
            .flex_col()
            .gap_2()
            .pt_3()
            .border_t_1()
            .border_color(cx.theme().border)
            .child(Self::exp_title(self.words.page(author), cx))
            .child(Self::not_drawn(self.words.page_not_drawn(), cx))
            .child(plain_text(fallback).debug_selector(|| "inbox-exp-page-fallback".into()))
    }

    /// A mock, told in its words as the web tells one it could not draw: the app draws no HTML.
    fn mock(
        &self,
        index: usize,
        frame: Div,
        title: Option<&str>,
        fallback: &str,
        author: &str,
        cx: &Context<Self>,
    ) -> Div {
        frame
            .child(Self::exp_title(self.words.mock(author), cx))
            .children(title.map(|title| {
                div()
                    .font_weight(FontWeight::BOLD)
                    .whitespace_normal()
                    .child(Prose::new(title.to_owned()))
            }))
            .child(Self::not_drawn(self.words.mock_not_drawn(), cx))
            .child(
                plain_text(fallback).debug_selector(move || format!("inbox-exp-{index}-fallback")),
            )
    }

    /// Where the numbers or the claims come from, after the web's word for a source.
    fn source(&self, index: usize, body: &str, cx: &Context<Self>) -> Div {
        div()
            .flex()
            .flex_wrap()
            .gap_x_1()
            .text_sm()
            .child(
                div()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.words.source()),
            )
            .child(linked_text(
                format!("inbox-exp-{index}-source"),
                body,
                cx.theme().link,
            ))
    }

    /// What changes, from what to what; the author's better or worse colours the value it changes to.
    fn delta_row(row: &DeltaRow, cx: &Context<Self>) -> Div {
        let after = match row.effect {
            Some(Effect::Better) => cx.theme().success,
            Some(Effect::Worse) => crate::colors::attention_text(cx.theme()),
            None => cx.theme().foreground,
        };
        div()
            .flex()
            .items_baseline()
            .justify_between()
            .gap_3()
            .child(
                div()
                    .whitespace_normal()
                    .text_color(cx.theme().muted_foreground)
                    .child(Prose::new(row.label.clone())),
            )
            .child(
                div()
                    .flex()
                    .flex_shrink_0()
                    .gap_1()
                    .whitespace_nowrap()
                    .child(row.before.clone())
                    .child("→")
                    .child(
                        div()
                            .font_weight(FontWeight::BOLD)
                            .text_color(after)
                            .child(row.after.clone()),
                    ),
            )
    }

    /// A value to compare by length: its label, its bar filled as far as it goes, and its number with the unit.
    /// The part's index and the bar's place in it name the bar's track and its fill.
    fn bar(
        (index, position): (usize, usize),
        bar: &Bar,
        unit: Option<&str>,
        cx: &Context<Self>,
    ) -> Div {
        div()
            .flex()
            .items_center()
            .gap_2()
            .text_sm()
            .child(
                div()
                    .w(BAR_LABEL)
                    .flex_shrink_0()
                    .whitespace_normal()
                    .child(Prose::new(bar.label.clone())),
            )
            .child(
                div()
                    .debug_selector(move || format!("inbox-exp-{index}-track-{position}"))
                    .flex_1()
                    .h(px(12.))
                    .rounded_full()
                    .bg(cx.theme().muted)
                    .child(
                        div()
                            .debug_selector(move || format!("inbox-exp-{index}-fill-{position}"))
                            .h_full()
                            .w(relative(bar.fill as f32))
                            .rounded_full()
                            .bg(cx.theme().primary),
                    ),
            )
            .child(div().flex_shrink_0().whitespace_nowrap().child(format!(
                "{}{}",
                bar.number,
                unit.unwrap_or_default()
            )))
    }

    /// An item of a checklist: a mark when it is done, its text, and the web's word for done or to do.
    fn check(&self, (index, position): (usize, usize), item: &Check, cx: &Context<Self>) -> Div {
        div()
            .flex()
            .items_baseline()
            .gap_2()
            .child(
                div()
                    .w(px(16.))
                    .flex_shrink_0()
                    .child(if item.is_done { "✓" } else { "" }),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_x_1()
                    .child(linked_text(
                        format!("inbox-exp-{index}-check-{position}"),
                        &item.text,
                        cx.theme().link,
                    ))
                    .child(
                        div()
                            .text_color(cx.theme().muted_foreground)
                            .child(if item.is_done {
                                self.words.done()
                            } else {
                                self.words.to_do()
                            }),
                    ),
            )
    }
}
