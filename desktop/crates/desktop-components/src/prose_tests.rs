use crate::{Drawn, Prose, line_break};
use gpui::{
    Context, FontWeight, HighlightStyle, IntoElement, Modifiers, Render, SharedString, StyledText,
    TestAppContext, TextLayout, Window, div, point, prelude::*, px,
};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

/// The test text system gives each character 0.6 of the font size, 6 px at a size of 10.
const CHARACTER: f32 = 6.0;

struct Page {
    columns: usize,
    text: &'static str,
    drawn: Rc<RefCell<Drawn>>,
    clicked: Rc<Cell<Option<usize>>>,
    links: Vec<std::ops::Range<usize>>,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let clicked = self.clicked.clone();
        let mut prose = Prose::new(self.text).report_into(self.drawn.clone());
        if !self.links.is_empty() {
            prose = prose
                .with_highlights(self.links.iter().map(|range| {
                    (
                        range.clone(),
                        HighlightStyle {
                            font_weight: Some(FontWeight::BOLD),
                            ..Default::default()
                        },
                    )
                }))
                .on_click("link", self.links.clone(), move |index, _, _| {
                    clicked.set(Some(index))
                });
        }
        div()
            .text_size(px(10.))
            .w(px(CHARACTER * self.columns as f32))
            .debug_selector(|| "text".into())
            .child(prose)
    }
}

fn page(columns: usize, text: &'static str) -> Page {
    Page {
        columns,
        text,
        drawn: Rc::default(),
        clicked: Rc::default(),
        links: Vec::new(),
    }
}

#[gpui::test]
fn a_closing_mark_brings_the_character_before_it_down_and_gpui_adds_no_wrap_of_its_own(
    cx: &mut TestAppContext,
) {
    let drawn: Rc<RefCell<Drawn>> = Rc::default();
    let shared = drawn.clone();
    let (_view, _cx) = cx.add_window_view(move |_, _| Page {
        drawn: shared,
        ..page(4, "あいうえ。おか")
    });
    assert_eq!(
        *drawn.borrow(),
        Drawn {
            lines: vec!["あいう".into(), "え。おか".into()],
            extra_wraps: 0
        }
    );
}

#[gpui::test]
fn a_line_feed_the_text_has_makes_one_line_end_and_no_empty_line(cx: &mut TestAppContext) {
    let drawn: Rc<RefCell<Drawn>> = Rc::default();
    let shared = drawn.clone();
    let (_view, _cx) = cx.add_window_view(move |_, _| Page {
        drawn: shared,
        ..page(5, "あい。\nうえお。")
    });
    assert_eq!(
        drawn.borrow().lines,
        vec!["あい。".to_string(), "うえお。".to_string()]
    );
}

#[gpui::test]
fn a_text_without_marks_is_wrapped_as_gpui_wraps_it_at_every_width(cx: &mut TestAppContext) {
    let texts = [
        "あいうえおかきくけこさしすせそ",
        "one two three four five six seven",
        "日本語 and English 混ぜた text です",
        "a-b c_d e.f ghij klmnop qrstuv",
    ];
    for text in texts {
        for columns in 3..24 {
            let drawn: Rc<RefCell<Drawn>> = Rc::default();
            let layout: Rc<RefCell<Option<TextLayout>>> = Rc::default();
            let (shared, shared_layout) = (drawn.clone(), layout.clone());
            let (_view, _) = cx.add_window_view(move |_, _| Page {
                drawn: shared,
                ..page(columns, text)
            });
            // The same text and width drawn by GPUI's own element.
            struct Plain(&'static str, usize, Rc<RefCell<Option<TextLayout>>>);
            impl Render for Plain {
                fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                    let styled = StyledText::new(SharedString::from(self.0));
                    *self.2.borrow_mut() = Some(styled.layout().clone());
                    div()
                        .text_size(px(10.))
                        .w(px(CHARACTER * self.1 as f32))
                        .child(styled)
                }
            }
            let (_plain, _) = cx.add_window_view(move |_, _| Plain(text, columns, shared_layout));
            let expected = layout.borrow().as_ref().expect("drawn").wrapped_text();
            let ours = drawn.borrow().lines.join("\n");
            let gpui_lines: Vec<&str> = expected.split('\n').collect();
            let our_lines: Vec<&str> = ours.split('\n').collect();
            assert_eq!(our_lines, gpui_lines, "{text:?} at {columns} columns");
        }
    }
}

#[gpui::test]
fn whatever_the_width_no_drawn_line_of_japanese_text_starts_or_ends_wrongly(
    cx: &mut TestAppContext,
) {
    let text = "このコンピュータでは決定に署名できません。決めるときは、スマートフォンか、鍵をハードウェアに保管したコンピュータで「Agency」を開いてください。（なお、設定でいつでも戻せます）";
    for columns in 10..40 {
        let drawn: Rc<RefCell<Drawn>> = Rc::default();
        let shared = drawn.clone();
        let (_view, _cx) = cx.add_window_view(move |_, _| Page {
            drawn: shared,
            ..page(columns, text)
        });
        let drawn = drawn.borrow();
        assert_eq!(
            drawn.extra_wraps, 0,
            "GPUI wrapped again at {columns} columns: {:?}",
            drawn.lines
        );
        for line in &drawn.lines {
            let (first, last) = (
                line.chars().next().unwrap(),
                line.chars().next_back().unwrap(),
            );
            assert!(
                line_break::may_break_between('あ', first) || std::ptr::eq(line, &drawn.lines[0]),
                "{line:?} starts with {first} at {columns} columns"
            );
            assert!(
                line_break::may_break_between(last, 'あ')
                    || std::ptr::eq(line, drawn.lines.last().unwrap()),
                "{line:?} ends with {last} at {columns} columns"
            );
        }
        assert_eq!(drawn.lines.concat(), text);
    }
}

#[gpui::test]
fn a_click_on_a_range_in_a_wrapped_text_is_the_range_in_the_text_as_it_was_given(
    cx: &mut TestAppContext,
) {
    // 4 columns: "あいうえ。おか" is drawn as "あいう" and "え。おか"; the link covers "お" in the second line, a byte offset that a line feed put in shifts by one.
    let text = "あいうえ。おか";
    let start = text.find('お').unwrap();
    let clicked: Rc<Cell<Option<usize>>> = Rc::default();
    let shared = clicked.clone();
    let (_view, cx) = cx.add_window_view(move |_, _| Page {
        clicked: shared,
        links: std::iter::once(start..start + 'お'.len_utf8()).collect(),
        ..page(4, text)
    });
    let bounds = cx.debug_bounds("text").expect("drawn");
    let line_height = bounds.size.height / 2.0;
    // The third column of the second line.
    cx.simulate_mouse_move(
        point(
            bounds.left() + px(CHARACTER * 2.5),
            bounds.top() + line_height * 1.5,
        ),
        None,
        Modifiers::default(),
    );
    cx.simulate_click(
        point(
            bounds.left() + px(CHARACTER * 2.5),
            bounds.top() + line_height * 1.5,
        ),
        Modifiers::default(),
    );
    assert_eq!(clicked.get(), Some(0));
    clicked.set(None);
    // The first line has no link.
    cx.simulate_mouse_move(
        point(
            bounds.left() + px(CHARACTER * 0.5),
            bounds.top() + line_height * 0.5,
        ),
        None,
        Modifiers::default(),
    );
    cx.simulate_click(
        point(
            bounds.left() + px(CHARACTER * 0.5),
            bounds.top() + line_height * 0.5,
        ),
        Modifiers::default(),
    );
    assert_eq!(clicked.get(), None);
}
