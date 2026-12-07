//! Text that wraps by the rules of `line_break`: the one element the app draws a sentence with, so that no line starts with "。" or ends with "「".
//!
//! GPUI's own text element breaks wherever the width runs out. This one measures the way GPUI does, breaks the text itself where `line_break` allows, hands the
//! text with those breaks to GPUI's shaper, and paints the lines. A text that has none of the marks is shaped exactly as GPUI's element shapes it. Highlights
//! and clickable ranges are in the bytes of the text as it was given.
use crate::line_break;
use gpui::{
    App, Bounds, CursorStyle, DispatchPhase, Element, ElementId, GlobalElementId, HighlightStyle,
    Hitbox, HitboxBehavior, InspectorElementId, IntoElement, LayoutId, MouseDownEvent,
    MouseUpEvent, Pixels, Point, SharedString, Size, TextRun, TextStyle, WhiteSpace, Window,
    WrappedLine,
};
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    ops::Range,
    rc::Rc,
};

/// What a click on a range does: the index of the range that was pressed and released on.
type OnClick = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// How a text was laid out the last time it was drawn: its lines, and how many times GPUI broke a line again after this element had (none when the widths agree).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Drawn {
    pub lines: Vec<String>,
    pub extra_wraps: usize,
}

/// A sentence or a paragraph, wrapped by the Japanese line rules.
pub struct Prose {
    text: SharedString,
    highlights: Vec<(Range<usize>, HighlightStyle)>,
    clickable: Vec<Range<usize>>,
    on_click: Option<OnClick>,
    id: Option<ElementId>,
    drawn: Option<Rc<RefCell<Drawn>>>,
}

impl Prose {
    pub fn new(text: impl Into<SharedString>) -> Self {
        Self {
            text: text.into(),
            highlights: Vec::new(),
            clickable: Vec::new(),
            on_click: None,
            id: None,
            drawn: None,
        }
    }

    /// Parts of the text drawn in their own style, in order and without overlap, as `StyledText::with_highlights` takes them.
    pub fn with_highlights(
        self,
        highlights: impl IntoIterator<Item = (Range<usize>, HighlightStyle)>,
    ) -> Self {
        Self {
            highlights: highlights.into_iter().collect(),
            ..self
        }
    }

    /// A press and release on one of `ranges` calls `listener` with the index of the range. The element needs the id for the press it keeps between two frames.
    pub fn on_click(
        self,
        id: impl Into<ElementId>,
        ranges: Vec<Range<usize>>,
        listener: impl Fn(usize, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            id: Some(id.into()),
            clickable: ranges,
            on_click: Some(Rc::new(listener)),
            ..self
        }
    }

    /// Writes how the text was laid out into `sink` each time it is drawn; for the tests of the screens that hold a `Prose`.
    pub fn report_into(self, sink: Rc<RefCell<Drawn>>) -> Self {
        Self {
            drawn: Some(sink),
            ..self
        }
    }

    fn runs(&self, style: &TextStyle) -> Vec<TextRun> {
        let mut runs = Vec::new();
        let mut at = 0;
        for (range, highlight) in &self.highlights {
            if at < range.start {
                runs.push(style.to_run(range.start - at));
            }
            runs.push(style.clone().highlight(*highlight).to_run(range.len()));
            at = range.end;
        }
        if at < self.text.len() {
            runs.push(style.to_run(self.text.len() - at));
        }
        runs
    }
}

/// The text with a line feed put in at each of `breaks` (byte offsets of the text), the runs cut to match, and where the line feeds are in the new text.
fn with_breaks(
    text: &str,
    runs: &[TextRun],
    breaks: &[usize],
) -> (String, Vec<TextRun>, Vec<usize>) {
    let mut broken = String::with_capacity(text.len() + breaks.len());
    let mut at = 0;
    let mut inserted = Vec::with_capacity(breaks.len());
    for &end in breaks {
        broken.push_str(&text[at..end]);
        inserted.push(broken.len());
        broken.push('\n');
        at = end;
    }
    broken.push_str(&text[at..]);
    let mut cut_runs = Vec::with_capacity(runs.len() + breaks.len());
    let mut next_break = breaks.iter().copied().peekable();
    let mut run_start = 0;
    for run in runs {
        let run_end = run_start + run.len;
        let mut start = run_start;
        loop {
            // The line feed of a break goes with the piece that starts there.
            let mut line_feeds = 0;
            while next_break.peek() == Some(&start) {
                line_feeds += 1;
                next_break.next();
            }
            let end = next_break
                .peek()
                .copied()
                .filter(|&split| split < run_end)
                .unwrap_or(run_end);
            if end > start || line_feeds > 0 {
                cut_runs.push(TextRun {
                    len: end - start + line_feeds,
                    ..run.clone()
                });
            }
            if end == run_end {
                break;
            }
            start = end;
        }
        run_start = run_end;
    }
    (broken, cut_runs, inserted)
}

/// The lines a shaped line is drawn in: itself, cut where GPUI wrapped it again.
fn visual_lines(line: &WrappedLine) -> Vec<String> {
    let starts = line.wrap_boundaries().iter().filter_map(|boundary| {
        Some(
            line.unwrapped_layout
                .runs
                .get(boundary.run_ix)?
                .glyphs
                .get(boundary.glyph_ix)?
                .index,
        )
    });
    let mut lines = Vec::new();
    let mut from = 0;
    for start in starts {
        lines.push(line.text[from..start].to_string());
        from = start;
    }
    lines.push(line.text[from..].to_string());
    lines
}

#[doc(hidden)]
pub struct Shaped {
    lines: Vec<WrappedLine>,
    /// Where the line feeds that were put in are, as byte offsets of the text with them.
    inserted: Vec<usize>,
    line_height: Pixels,
    wrap_width: Option<Pixels>,
    size: Size<Pixels>,
    bounds: Option<Bounds<Pixels>>,
}

impl Shaped {
    /// The byte of the text as it was given for the pixel, as `Ok` if it is on a character and `Err` if it is beside one.
    fn index_for_position(&self, position: Point<Pixels>) -> Result<usize, usize> {
        let bounds = self.bounds.ok_or(0_usize)?;
        let mut origin = bounds.origin;
        let mut line_start = 0;
        for line in &self.lines {
            let bottom = origin.y + line.size(self.line_height).height;
            if position.y > bottom {
                origin.y = bottom;
                line_start += line.len() + 1;
                continue;
            }
            return match line.index_for_position(position - origin, self.line_height) {
                Ok(inside) => Ok(self.given(line_start + inside)),
                Err(inside) => Err(self.given(line_start + inside)),
            };
        }
        Err(self.given(line_start.saturating_sub(1)))
    }

    /// A byte of the text with the line feeds that were put in, as a byte of the text that was given.
    fn given(&self, shaped: usize) -> usize {
        shaped - self.inserted.iter().filter(|&&at| at < shaped).count()
    }
}

#[doc(hidden)]
pub type Layout = Rc<RefCell<Option<Shaped>>>;

impl Element for Prose {
    type RequestLayoutState = Layout;
    type PrepaintState = Option<Hitbox>;

    fn id(&self) -> Option<ElementId> {
        self.id.clone()
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        _cx: &mut App,
    ) -> (LayoutId, Layout) {
        let layout: Layout = Rc::default();
        let style = window.text_style();
        let font_size = style.font_size.to_pixels(window.rem_size());
        let line_height = style
            .line_height
            .to_pixels(font_size.into(), window.rem_size());
        let runs = self.runs(&style);
        let text = self.text.clone();
        let state = layout.clone();
        let layout_id = window.request_measured_layout(
            Default::default(),
            move |known, available, window, _cx| {
                let wrap_width = if style.white_space == WhiteSpace::Normal {
                    known.width.or(match available.width {
                        gpui::AvailableSpace::Definite(width) => Some(width),
                        _ => None,
                    })
                } else {
                    None
                };
                if let Some(shaped) = state.borrow().as_ref()
                    && wrap_width.is_none_or(|width| Some(width) == shaped.wrap_width)
                {
                    return shaped.size;
                }
                let breaks = match wrap_width {
                    Some(width) if line_break::has_marks(&text) => {
                        let mut widths: HashMap<char, f32> = HashMap::new();
                        let system = window.text_system().clone();
                        let mut advance = |character: char| {
                            *widths.entry(character).or_insert_with(|| {
                                let mut buffer = [0; 4];
                                let one = character.encode_utf8(&mut buffer);
                                f32::from(
                                    system
                                        .layout_line(
                                            &*one,
                                            font_size,
                                            &[style.to_run(one.len())],
                                            None,
                                        )
                                        .width,
                                )
                            })
                        };
                        line_break::lines(&text, f32::from(width), &mut advance)
                            .into_iter()
                            .skip(1)
                            .map(|range| range.start)
                            // The first line of a paragraph begins after a line feed the text already has.
                            .filter(|&start| !text[..start].ends_with('\n'))
                            .collect::<Vec<_>>()
                    }
                    _ => Vec::new(),
                };
                let (broken, cut_runs, inserted) = with_breaks(&text, &runs, &breaks);
                let Ok(lines) = window.text_system().shape_text(
                    broken.into(),
                    font_size,
                    &cut_runs,
                    wrap_width,
                    None,
                ) else {
                    *state.borrow_mut() = Some(Shaped {
                        lines: Vec::new(),
                        inserted,
                        line_height,
                        wrap_width,
                        size: Size::default(),
                        bounds: None,
                    });
                    return Size::default();
                };
                let mut size = Size::<Pixels>::default();
                for line in &lines {
                    let line_size = line.size(line_height);
                    size.height += line_size.height;
                    size.width = size.width.max(line_size.width).ceil();
                }
                *state.borrow_mut() = Some(Shaped {
                    lines: lines.into_iter().collect(),
                    inserted,
                    line_height,
                    wrap_width,
                    size,
                    bounds: None,
                });
                size
            },
        );
        (layout_id, layout)
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        layout: &mut Layout,
        window: &mut Window,
        _cx: &mut App,
    ) -> Option<Hitbox> {
        if let Some(shaped) = layout.borrow_mut().as_mut() {
            shaped.bounds = Some(bounds);
        }
        self.on_click
            .as_ref()
            .map(|_| window.insert_hitbox(bounds, HitboxBehavior::Normal))
    }

    fn paint(
        &mut self,
        id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        layout: &mut Layout,
        hitbox: &mut Option<Hitbox>,
        window: &mut Window,
        cx: &mut App,
    ) {
        let align = window.text_style().text_align;
        if let (Some(sink), Some(shaped)) = (&self.drawn, layout.borrow().as_ref()) {
            *sink.borrow_mut() = Drawn {
                lines: shaped.lines.iter().flat_map(visual_lines).collect(),
                extra_wraps: shaped
                    .lines
                    .iter()
                    .map(|line| line.wrap_boundaries().len())
                    .sum(),
            };
        }
        if let Some(shaped) = layout.borrow().as_ref() {
            let mut origin = bounds.origin;
            for line in &shaped.lines {
                line.paint_background(origin, shaped.line_height, align, Some(bounds), window, cx)
                    .ok();
                line.paint(origin, shaped.line_height, align, Some(bounds), window, cx)
                    .ok();
                origin.y += line.size(shaped.line_height).height;
            }
        }
        if let (Some(on_click), Some(hitbox), Some(id)) =
            (self.on_click.clone(), hitbox.clone(), id)
        {
            let clickable = Rc::new(std::mem::take(&mut self.clickable));
            let over_link: Rc<dyn Fn(Point<Pixels>) -> Option<usize>> = Rc::new({
                let (layout, clickable) = (layout.clone(), clickable.clone());
                move |position| {
                    let at = layout
                        .borrow()
                        .as_ref()?
                        .index_for_position(position)
                        .ok()?;
                    clickable
                        .iter()
                        .any(|range| range.contains(&at))
                        .then_some(at)
                }
            });
            window.with_element_state::<Rc<Cell<Option<usize>>>, _>(id, |pressed, window| {
                let pressed = pressed.unwrap_or_default();
                if over_link(window.mouse_position()).is_some() {
                    window.set_cursor_style(CursorStyle::PointingHand, &hitbox);
                }
                window.on_mouse_event({
                    let (pressed, hitbox, over_link) =
                        (pressed.clone(), hitbox.clone(), over_link.clone());
                    move |event: &MouseDownEvent, phase, window, _| {
                        if phase == DispatchPhase::Bubble && hitbox.is_hovered(window) {
                            pressed.set(over_link(event.position));
                        }
                    }
                });
                window.on_mouse_event({
                    let pressed = pressed.clone();
                    move |event: &MouseUpEvent, phase, window, cx| {
                        if phase != DispatchPhase::Bubble {
                            return;
                        }
                        let Some(down) = pressed.take() else { return };
                        if hitbox.is_hovered(window)
                            && let Some(up) = over_link(event.position)
                            && let Some(index) = clickable
                                .iter()
                                .position(|range| range.contains(&down) && range.contains(&up))
                        {
                            on_click(index, window, cx);
                        }
                    }
                });
                ((), pressed)
            });
        }
    }
}

impl IntoElement for Prose {
    type Element = Self;

    fn into_element(self) -> Self {
        self
    }
}
