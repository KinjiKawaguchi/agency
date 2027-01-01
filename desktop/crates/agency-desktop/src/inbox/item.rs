//! The open item, as the web's open request (`web/src/pages/inbox/ui/request/InboxItem.tsx`, `Feed.tsx`, `SignDetail.tsx`).
//! Read-only: the box that decides, and the note that an explanation changed, come with deciding.
use super::{InboxView, body::group_label};
use desktop_components::Prose;
use desktop_inbox::{ChangeDetail, Detail, ItemKey, PostLine, Poster, RequestDetail, utc_millis};
use desktop_words::integer;
use gpui::{ClipboardItem, Div, FontWeight, SharedString, div, prelude::*, px};
use gpui_component::{ActiveTheme, Selectable, Sizable, button::*};

/// The command that signs the held changes together, the app's own text and never the node's.
const ROOT_SIGN: &str = "agency root-sign";

impl InboxView {
    /// How long ago a node's time was, or nothing for a time not in the protocol's form: what the node wrote there
    /// is never drawn in its place.
    fn when(&self, at: &str) -> Option<String> {
        utc_millis(at).map(|time| self.words.ago((self.clock)() - time))
    }

    /// A time drawn bare: how long ago it was, or the web's word for a time that cannot be read (`time.unknown`).
    pub(super) fn time(&self, at: &str) -> String {
        self.when(at)
            .unwrap_or_else(|| self.words.time_unknown().to_owned())
    }

    /// Who raised the request and when. The web's word for an unreadable time does not read inside this sentence,
    /// so for such a time the line is the word alone, as the web's rule for its time words says.
    pub(super) fn raised(&self, author: &str, at: &str) -> String {
        match self.when(at) {
            Some(when) => self.words.from(author, &when),
            None => self.words.time_unknown().to_owned(),
        }
    }

    /// The open item's place: the item, or with nothing open the line that says how to open one, only beside rows
    /// to open. Beside a list being read, empty, failed or with every row hidden, it is blank: the list says why.
    pub(super) fn item_pane(
        &self,
        has_back: bool,
        is_columned: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let detail = self
            .inbox
            .selected()
            .and_then(|row| self.inbox.data()?.detail(&row.key));
        match detail {
            Some(Detail::Request(detail)) => self.request(&detail, has_back, is_columned, cx),
            Some(Detail::RootChange(detail)) => self.change(&detail, has_back, cx),
            None if self.inbox.visible().is_some_and(|rows| !rows.is_empty()) => div().p_4().child(
                div()
                    .debug_selector(|| "inbox-nothing-open".into())
                    .text_color(cx.theme().muted_foreground)
                    .child(Prose::new(self.words.nothing_open())),
            ),
            None => div(),
        }
    }

    fn back(&self, cx: &mut Context<Self>) -> Button {
        Button::new("inbox-back")
            .debug_selector(|| "inbox-back".into())
            .ghost()
            .label(format!("‹ {}", self.words.back()))
            .on_click(cx.listener(|this, _, window, cx| this.close_item(window, cx)))
    }

    fn tag(label: impl Into<SharedString>, cx: &Context<Self>) -> Div {
        div()
            .px_2()
            .rounded_md()
            .text_xs()
            .bg(cx.theme().muted)
            .text_color(cx.theme().muted_foreground)
            .child(label.into())
    }

    /// The title, which takes the focus when the item opens so that reading starts there.
    fn title(&self, title: &str) -> Div {
        div()
            .debug_selector(|| "inbox-item-title".into())
            .track_focus(&self.title_focus)
            .text_xl()
            .font_weight(FontWeight::SEMIBOLD)
            .whitespace_normal()
            .child(Prose::new(title.to_owned()))
    }

    fn scroller(&self, cx: &mut Context<Self>) -> gpui::Stateful<Div> {
        div()
            .id("inbox-item")
            .debug_selector(|| "inbox-item".into())
            .track_scroll(&self.item_scroll)
            // Whether the box is in view comes from where the last frame drew it, so a scroll is drawn twice: once
            // to move, and once more to tell the bar where the box went.
            .on_scroll_wheel(cx.listener(|_, _, window, cx| {
                cx.notify();
                let view = cx.entity();
                window.on_next_frame(move |_, cx| view.update(cx, |_, cx| cx.notify()));
            }))
            .size_full()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_4()
            .p_4()
    }

    fn request(
        &self,
        detail: &RequestDetail<'_>,
        has_back: bool,
        is_columned: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let (shown, folded) = detail.shown_posts(self.opened.is_unfolded);
        let fold = if folded > 0 {
            Some(
                Button::new("inbox-show-older")
                    .debug_selector(move || format!("inbox-show-older-{folded}"))
                    .label(self.words.show_older(folded))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.opened.is_unfolded = true;
                        cx.notify();
                    })),
            )
        } else if detail.is_long() {
            Some(
                Button::new("inbox-fold-older")
                    .debug_selector(|| "inbox-fold-older".into())
                    .label(self.words.fold_older())
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.opened.is_unfolded = false;
                        cx.notify();
                    })),
            )
        } else {
            None
        };
        // The scroller's children are flat, so that the first explanation is its last child to scroll to.
        let decide = self.decide_box(detail, is_columned, cx);
        let is_box_in_flow = decide.is_some() && !is_columned;
        let first_index = 1
            + usize::from(is_box_in_flow)
            + usize::from(detail.is_long())
            + shown.len()
            + usize::from(fold.is_some());
        let bar = if is_columned {
            None
        } else {
            self.decide_bar(detail, cx)
        };
        let has_bar = bar.is_some();
        let (in_flow, column) = if is_columned {
            (None, decide)
        } else {
            (decide, None)
        };
        let item = div()
            .size_full()
            .relative()
            .child(
                self.scroller(cx)
                    .when(has_bar, |el| el.pb(px(72.)))
                    .child(self.request_head(detail, has_back, cx))
                    .children(in_flow)
                    .when(detail.is_long(), |el| {
                        el.child(
                            div().child(
                                Button::new("inbox-jump-first")
                                    .debug_selector(|| "inbox-jump-first".into())
                                    .ghost()
                                    .label(self.words.jump_to_first())
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.item_scroll.scroll_to_top_of_item(first_index);
                                        cx.notify();
                                    })),
                            ),
                        )
                    })
                    .children(
                        shown
                            .iter()
                            .enumerate()
                            .map(|(index, post)| self.post(index, post, cx)),
                    )
                    .children(fold.map(|button| div().child(button)))
                    .child(self.first_post(detail, cx)),
            )
            .children(bar);
        match column {
            None => item,
            // From the columned width the box stands beside the posts, in a column that scrolls by itself.
            Some(decide) => div()
                .size_full()
                .flex()
                .child(div().flex_1().min_w_0().h_full().child(item))
                .child(
                    div()
                        .id("inbox-act")
                        .debug_selector(|| "inbox-act".into())
                        .w(ACT_COLUMN)
                        .flex_none()
                        .h_full()
                        .overflow_y_scroll()
                        .py_4()
                        .pr_4()
                        .child(decide),
                ),
        }
    }

    fn request_head(
        &self,
        detail: &RequestDetail<'_>,
        has_back: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let ItemKey::Request { team, .. } = &detail.row.key else {
            unreachable!("a request's key is a request's")
        };
        let team = team.clone();
        let is_only_here = self
            .inbox
            .filters()
            .scopes()
            .contains(&desktop_inbox::Scope::Team(team.clone()));
        let author = detail
            .row
            .author_label
            .as_deref()
            .unwrap_or(&detail.request.from);
        div()
            .flex()
            .flex_col()
            .gap_2()
            .when(has_back, |el| el.child(div().child(self.back(cx))))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .child(Self::tag(group_label(self.words, detail.row.group), cx))
                    .child(
                        Button::new("inbox-item-place")
                            .debug_selector(move || {
                                format!(
                                    "inbox-item-place-{}",
                                    if is_only_here { "only" } else { "all" }
                                )
                            })
                            .ghost()
                            .xsmall()
                            .label(detail.place.clone())
                            .tooltip(self.words.only_this_team())
                            .selected(is_only_here)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.inbox = this
                                    .inbox
                                    .with_filters(this.inbox.filters().toggle_only_team(&team));
                                cx.notify();
                            })),
                    ),
            )
            .child(self.title(detail.row.title()))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_x_3()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.raised(author, &detail.request.created_at))
                    .when(detail.blocked > 0, |el| {
                        el.child(
                            div()
                                .debug_selector(|| "inbox-blocked".into())
                                .child(self.words.blocked(detail.blocked)),
                        )
                    }),
            )
    }

    fn who(&self, poster: &Poster, at: &str, choice: Option<&str>, cx: &Context<Self>) -> Div {
        let name = match poster {
            Poster::Viewer => self.words.you().to_owned(),
            Poster::Named(name) => name.clone(),
        };
        div()
            .flex()
            .flex_wrap()
            .gap_x_2()
            .text_xs()
            .text_color(cx.theme().muted_foreground)
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(cx.theme().foreground)
                    .child(name),
            )
            .when_some(choice, |el, choice| el.child(self.words.chose(choice)))
            .child(self.time(at))
    }

    fn post(&self, index: usize, post: &PostLine<'_>, cx: &Context<Self>) -> Div {
        let selector = match post.poster {
            Poster::Viewer => format!("inbox-post-{index}-you"),
            Poster::Named(_) => format!("inbox-post-{index}"),
        };
        div()
            .debug_selector(move || selector)
            .flex()
            .flex_col()
            .gap_1()
            .pb_3()
            .border_b_1()
            .border_color(cx.theme().border)
            .child(self.who(&post.poster, post.at, post.choice, cx))
            .when(!post.text.is_empty(), |el| {
                el.child(
                    div()
                        .whitespace_normal()
                        .child(Prose::new(post.text.to_owned())),
                )
            })
    }

    /// The first explanation, last: its author, its time, the request's explanation (or its context as plain text,
    /// for a request without one), and the document behind its fold, shown as the Markdown it is written in.
    fn first_post(&self, detail: &RequestDetail<'_>, cx: &mut Context<Self>) -> Div {
        let request = detail.request;
        let author = detail.row.author_label.as_deref().unwrap_or(&request.from);
        let is_open = self.opened.is_document_open;
        div()
            .debug_selector(|| "inbox-first-post".into())
            .flex()
            .flex_col()
            .gap_2()
            .child(self.who(
                &Poster::Named(author.to_owned()),
                &request.created_at,
                None,
                cx,
            ))
            .map(|el| match &detail.explanation {
                Some(explanation) => el.child(self.explanation(explanation, author, cx)),
                None => el.when(!request.context.is_empty(), |el| {
                    el.child(
                        div()
                            .debug_selector(|| "inbox-context".into())
                            .whitespace_normal()
                            .child(Prose::new(request.context.clone())),
                    )
                }),
            })
            .when_some(request.document.as_ref(), |el, document| {
                // The web counts the document's length in UTF-16 units, as JavaScript does.
                let characters = integer(document.encode_utf16().count());
                el.child(
                    div().child(
                        Button::new("inbox-read-document")
                            .debug_selector(|| "inbox-read-document".into())
                            .ghost()
                            .label(self.words.read_document(&characters))
                            .selected(is_open)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.opened.is_document_open = !this.opened.is_document_open;
                                cx.notify();
                            })),
                    ),
                )
                .when(is_open, |el| {
                    el.child(
                        div()
                            .debug_selector(|| "inbox-document".into())
                            .p_3()
                            .rounded_md()
                            .bg(cx.theme().muted)
                            .whitespace_normal()
                            .child(Prose::new(document.clone())),
                    )
                })
            })
    }

    /// A change held for the root key's signature: it is signed at the root key's node, with the app's command.
    fn change(&self, detail: &ChangeDetail<'_>, has_back: bool, cx: &mut Context<Self>) -> Div {
        div().size_full().child(
            self.scroller(cx)
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .when(has_back, |el| el.child(div().child(self.back(cx))))
                        .child(
                            div()
                                .flex()
                                .gap_2()
                                .child(Self::tag(self.words.signature(), cx))
                                .child(Self::tag(detail.row.org_label.clone(), cx)),
                        )
                        .child(self.title(detail.row.title()))
                        .child(
                            div()
                                .text_sm()
                                .text_color(cx.theme().muted_foreground)
                                .child(self.time(&detail.change.received_at)),
                        ),
                )
                .child(
                    div()
                        .debug_selector(|| "inbox-sign-here".into())
                        .flex()
                        .flex_col()
                        .gap_2()
                        .p_3()
                        .rounded_md()
                        .border_1()
                        .border_color(cx.theme().border)
                        .child(
                            div()
                                .whitespace_normal()
                                .child(Prose::new(self.words.sign_here())),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(div().font_family("monospace").child(ROOT_SIGN))
                                .child(
                                    Button::new("inbox-copy")
                                        .debug_selector(|| "inbox-copy".into())
                                        .ghost()
                                        .label(self.words.copy())
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            cx.write_to_clipboard(ClipboardItem::new_string(
                                                ROOT_SIGN.to_owned(),
                                            ));
                                            this.opened.is_copied = true;
                                            cx.notify();
                                        })),
                                ),
                        )
                        .when(self.opened.is_copied, |el| {
                            el.child(
                                div()
                                    .debug_selector(|| "inbox-copied".into())
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(self.words.copied()),
                            )
                        }),
                ),
        )
    }
}

/// The width from which the list and the open item are side by side (the web's `WIDE`).
pub(crate) const WIDE: gpui::Pixels = px(720.);
/// The width from which the box to decide stands in a column beside the posts, and the bar is not drawn (the web's
/// `min-width: 1400px`).
pub(super) const COLUMNED: gpui::Pixels = px(1400.);
/// The width of that column.
pub(super) const ACT_COLUMN: gpui::Pixels = px(390.);
