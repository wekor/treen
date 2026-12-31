//! Layout and painting of single text runs without hard breaks.

use super::SelectableBlock;
use crate::ActiveTheme as _;
use gpui::*;
use std::{cell::Cell, rc::Rc, slice, sync::Arc};
use treen_base::input::{LineTarget, SelectableLine};

pub(super) fn paint_background(bounds: Bounds<Pixels>, window: &mut Window, cx: &App) {
    let theme = cx.theme();
    let padding = theme.space().s4;
    let chip = bounds.extend(Edges {
        left: padding,
        right: padding,
        ..Default::default()
    });
    window.paint_quad(fill(chip, theme.muted).corner_radii(theme.radius().r6));
}

// GPUI shares an unwrapped layout until the text, font or font generation
// changes. Its identity also distinguishes equal-width strings with different
// line break opportunities.
struct LineKey {
    line: Arc<LineLayout>,
    measure: Rc<Measure>,
}

// Store one decorated line only while the column constrains the text.
// LineKey already identifies the font and source. Only paint decorations
// can change while the unwrapped layout stays the same.
struct Wrapped {
    decoration: DecorationRun,
    line: WrappedLine,
    fractional: bool,
}

#[derive(Default)]
struct Measure {
    wrapped: Cell<Option<Rc<Wrapped>>>,
}

impl Measure {
    fn get(&self) -> Option<Rc<Wrapped>> {
        let value = self.wrapped.take();
        self.wrapped.set(value.clone());
        value
    }
}

impl PartialEq for LineKey {
    fn eq(&self, previous: &Self) -> bool {
        if !Arc::ptr_eq(&self.line, &previous.line) {
            return false;
        }
        let cached = previous.measure.get();
        let current = self.measure.get();
        if cached.as_ref().is_some_and(|line| line.fractional) || current.as_ref().is_some_and(|line| line.fractional) {
            return Rc::ptr_eq(&self.measure, &previous.measure);
        }
        // GPUI compares the new key with the previous one and may skip
        // measurement. Carry over only a paint hint. A cache miss is fine:
        // painting checks the actual width and decorations before reuse.
        if current.is_none() {
            self.measure.wrapped.set(cached);
        }
        true
    }
}

#[derive(Clone)]
pub(super) struct Metrics {
    run: TextRun,
    line: Arc<LineLayout>,
    height: Pixels,
    wrap: bool,
    code: bool,
    align: TextAlign,
}

struct InlineText {
    source: Text,
    metrics: Metrics,
}

impl Metrics {
    pub(super) fn new(source: &SharedString, code: bool, style: TextStyle, window: &Window) -> Self {
        let font_size = style.font_size.to_pixels(window.rem_size());
        let run = style.to_run(source.len());
        let line = window
            .text_system()
            .layout_line(source, font_size, slice::from_ref(&run), None);
        let height = window.pixel_snap(style.line_height.to_pixels(font_size.into(), window.rem_size()));
        Self {
            run,
            line,
            height,
            wrap: style.white_space == WhiteSpace::Normal,
            code,
            align: style.text_align,
        }
    }

    fn size(&self) -> Size<Pixels> {
        size(self.line.width.ceil(), self.height)
    }

    pub(super) fn label(self, source: Text, window: &Window, cx: &App) -> AnyElement {
        let source = if source.id().is_some() && !window.is_a11y_active() && !window.is_inspector_picking(cx) {
            Text::new_inaccessible(source.text().clone())
        } else {
            source
        };
        InlineText { source, metrics: self }.into_any()
    }

    pub(super) fn selectable(self, source: Text, id: ElementId, window: &mut Window, cx: &mut App) -> AnyElement {
        let code = self.code;
        let (root, state) = LineTarget::mount(id, source.text().clone(), window, cx);
        SelectableInline {
            text: InlineText { source, metrics: self },
            block: SelectableBlock::new(root, state, code, window, cx),
        }
        .into_any()
    }

    fn wrapped(
        &self,
        source: &SharedString,
        width: Pixels,
        measured: &Measure,
        window: &Window,
    ) -> Option<Rc<Wrapped>> {
        let cached = measured.wrapped.take();
        if !self.wrap || width >= self.size().width {
            return None;
        }
        let wrapped = if let Some(cached) = cached
            && cached.line.wrap_width == Some(width)
            && cached.decoration.len == self.run.len as u32
            && cached.decoration.color == self.run.color
            && cached.decoration.background_color == self.run.background_color
            && cached.decoration.underline == self.run.underline
            && cached.decoration.strikethrough == self.run.strikethrough
        {
            cached
        } else {
            // Even a line that just fits may break when the edges round down.
            let fractional = window.pixel_snap(width) != width;
            if !fractional && width >= self.line.width {
                return None;
            }
            let line = window
                .text_system()
                .shape_text(
                    source.clone(),
                    self.line.font_size,
                    slice::from_ref(&self.run),
                    Some(width),
                    None,
                )
                .ok()?
                .pop()?;
            Rc::new(Wrapped {
                decoration: self.decoration(),
                line,
                fractional,
            })
        };
        measured.wrapped.set(Some(wrapped.clone()));
        Some(wrapped)
    }

    fn content(
        &self,
        source: &SharedString,
        mut bounds: Bounds<Pixels>,
        measured: &Measure,
        window: &Window,
        cx: &App,
    ) -> (Bounds<Pixels>, Option<Rc<Wrapped>>) {
        if self.code {
            let padding = window.pixel_snap(cx.theme().space().s4);
            bounds.origin.x += padding;
            bounds.size.width = (bounds.size.width - padding * 2.).max(px(0.));
        }
        let width = measured
            .get()
            .filter(|line| line.fractional)
            .and_then(|line| line.line.wrap_width)
            .unwrap_or(bounds.size.width);
        // A tall sibling can stretch the box. Keep the background on the text.
        let wrapped = self.wrapped(source, width, measured, window);
        bounds.size.height = wrapped
            .as_ref()
            .map_or(self.height, |w| w.line.size(self.height).height);
        (bounds, wrapped)
    }

    fn paint(&self, bounds: Bounds<Pixels>, cached: Option<&Wrapped>, window: &mut Window, cx: &mut App) {
        if let Err(error) = self.draw(bounds, cached, window, cx) {
            log::error!("Unable to paint text: {error:#}");
        }
    }

    fn decoration(&self) -> DecorationRun {
        DecorationRun {
            len: self.run.len as u32,
            color: self.run.color,
            background_color: self.run.background_color,
            underline: self.run.underline,
            strikethrough: self.run.strikethrough,
        }
    }

    fn draw(&self, bounds: Bounds<Pixels>, cached: Option<&Wrapped>, window: &mut Window, cx: &mut App) -> Result<()> {
        let align = self.align;
        if let Some(cached) = cached {
            let line = &cached.line;
            line.paint_background(bounds.origin, self.height, align, Some(bounds), window, cx)?;
            return line.paint(bounds.origin, self.height, align, Some(bounds), window, cx);
        }
        let runs = [self.decoration()];
        let width = Some(bounds.size.width);
        self.line
            .paint_background(bounds.origin, self.height, align, width, &runs, window, cx)?;
        self.line
            .paint(bounds.origin, self.height, align, width, &runs, window, cx)
    }
}

// Buttons already expose the full label. Keep one shrinkable layout box
// for a single line and let GPUI handle wrapping and explicit line breaks.
pub(crate) fn button_label(label: SharedString) -> AnyElement {
    ButtonLabel(label).into_any()
}

struct ButtonLabel(SharedString);
enum LabelLayout {
    Line(Metrics),
    Block(AnyElement),
}

impl Element for ButtonLabel {
    type RequestLayoutState = LabelLayout;
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }
    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, LabelLayout) {
        let text = window.text_style();
        if text.white_space != WhiteSpace::Nowrap || self.0.contains('\n') || text.line_clamp.is_some() {
            let mut block = super::span::clipped_label(self.0.clone());
            return (block.request_layout(window, cx), LabelLayout::Block(block));
        }
        let line = Metrics::new(&self.0, false, text, window);
        let mut style = Style {
            size: line.size().map(Into::into),
            ..Default::default()
        };
        style.min_size.width = px(0.).into();
        (window.request_layout(style, [], cx), LabelLayout::Line(line))
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        layout: &mut LabelLayout,
        window: &mut Window,
        cx: &mut App,
    ) {
        if let LabelLayout::Block(block) = layout {
            block.prepaint(window, cx);
        }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        layout: &mut LabelLayout,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let metrics = match layout {
            LabelLayout::Block(block) => return block.paint(window, cx),
            LabelLayout::Line(line) => line,
        };
        if !bounds.intersects(&window.content_mask().bounds) {
            return;
        }
        if metrics.line.width > bounds.size.width {
            let size = metrics.line.font_size;
            let (text, runs) = cx
                .text_system()
                .line_wrapper(metrics.run.font.clone(), size)
                .truncate_line(
                    self.0.clone(),
                    bounds.size.width,
                    "…",
                    slice::from_ref(&metrics.run),
                    TruncateFrom::End,
                );
            let len = text.len();
            metrics.line = window.text_system().layout_line(text, size, &runs, None);
            metrics.run.len = len;
        }
        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            metrics.paint(bounds, None, window, cx)
        });
    }
}

impl Element for InlineText {
    type RequestLayoutState = Rc<Measure>;
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        Element::id(&self.source)
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn a11y_role(&self) -> Option<Role> {
        self.source.a11y_role()
    }

    fn write_a11y_info(&self, node: &mut accesskit::Node) {
        self.source.write_a11y_info(node);
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let mut style = Style::default();
        let natural = self.metrics.size();
        if self.metrics.code {
            let padding = cx.theme().space().s4;
            style.max_size.width = (natural.width + padding * 2.).into();
            style.padding.left = padding.into();
            style.padding.right = padding.into();
        }

        // Paint normally recovers the wrap width from the content box. A
        // percentage column can lose a fraction of a pixel when GPUI snaps
        // its edges. Keep the exact width in that case and remeasure next
        // frame, since the cached size alone cannot recover the line breaks.
        let state = Rc::<Measure>::default();
        let metrics = self.metrics.clone();
        let source = self.source.text().clone();
        let key = (
            metrics.height,
            metrics.wrap,
            LineKey {
                line: metrics.line.clone(),
                measure: state.clone(),
            },
        );
        let measured = state.clone();
        let id = window.request_keyed_measured_layout(style, key, move |known, space, window, _| {
            let space = if metrics.code {
                space.width
            } else {
                known.width.map(AvailableSpace::Definite).unwrap_or(space.width)
            };
            let AvailableSpace::Definite(width) = space else {
                measured.wrapped.set(None);
                return natural;
            };
            let Some(line) = metrics.wrapped(&source, width, &measured, window) else {
                return natural;
            };
            let wrapped = line.line.size(metrics.height);
            size(wrapped.width.ceil(), wrapped.height)
        });
        (id, state)
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        _: &mut Window,
        _: &mut App,
    ) {
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        measured: &mut Self::RequestLayoutState,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        if bounds.top() < window.content_mask().bounds.bottom() {
            let (bounds, wrapped) = self.metrics.content(self.source.text(), bounds, measured, window, cx);
            if self.metrics.code {
                paint_background(bounds, window, cx);
            }
            self.metrics.paint(bounds, wrapped.as_deref(), window, cx);
        }
    }
}

// Selection and the menu use the exact same line breaks as the plain
// label. Only the text, not its horizontal padding, is a pointer target.
struct SelectableInline {
    text: InlineText,
    block: SelectableBlock<LineTarget>,
}

impl Element for SelectableInline {
    type RequestLayoutState = Rc<Measure>;
    type PrepaintState = (Hitbox, Option<Rc<Wrapped>>);

    fn id(&self) -> Option<ElementId> {
        if self.block.semantic {
            self.block.root.label().and_then(Element::id)
        } else {
            None
        }
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        self.block.root.label().and_then(Element::source_location)
    }

    fn a11y_role(&self) -> Option<Role> {
        self.block.root.label().and_then(Element::a11y_role)
    }

    fn write_a11y_info(&self, node: &mut accesskit::Node) {
        if let Some(root) = self.block.root.label() {
            root.write_a11y_info(node);
        }
    }

    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        self.text.request_layout(id, inspector, window, cx)
    }

    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        measured: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let (bounds, wrapped) = self
            .text
            .metrics
            .content(self.text.source.text(), bounds, measured, window, cx);
        let hitbox = self
            .block
            .root
            .prepaint(&self.block.state, id, inspector, bounds, window, cx);
        (hitbox, wrapped)
    }

    fn paint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        (hitbox, wrapped): &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let bounds = hitbox.bounds;
        let metrics = &self.text.metrics;

        if metrics.code {
            paint_background(bounds, window, cx);
        }
        self.block.keyboard_menu(hitbox, window);
        self.block
            .root
            .paint(&self.block.state, id, inspector, bounds, window, cx);
        SelectableLine {
            unwrapped: &metrics.line,
            wrapped: wrapped.as_ref().map(|w| &w.line),
            height: metrics.height,
            align: metrics.align,
        }
        .paint(&self.block.state, cx.theme().text_selection, hitbox, window, cx);
        // An active drag can finish outside the clip.
        if bounds.top() < window.content_mask().bounds.bottom() {
            metrics.paint(bounds, wrapped.as_deref(), window, cx);
        }
        self.block.focus_ring(bounds, window, cx);
    }
}
