//! Text leaves inheriting type styles without an interactive container.

use gpui::*;

// Only GPUI's plain text elements can share a layout slot with the span.
// A custom child can carry its own sizing or positioning. Keep its block.
// String and Cow<str> already become SharedString through IntoElement.
pub(super) fn plain_text(child: &mut AnyElement) -> Option<Text> {
    if let Some(text) = child.downcast_mut::<SharedString>() {
        return Some(Text::new_inaccessible(text.clone()));
    }
    if let Some(text) = child.downcast_mut::<&'static str>() {
        return Some(Text::new_inaccessible(SharedString::new_static(text)));
    }
    child.downcast_mut::<Text>().cloned()
}

pub(super) fn plain(child: AnyElement, text: TextStyleRefinement) -> AnyElement {
    Span {
        child,
        text,
        layout: Layout::Inline,
    }
    .into_any()
}

pub(super) fn inline_code(child: AnyElement, text: TextStyleRefinement) -> AnyElement {
    Span {
        child,
        text,
        layout: Layout::InlineCode,
    }
    .into_any()
}

pub(super) fn clipped_label(label: SharedString) -> AnyElement {
    Span {
        child: label.into_any_element(),
        text: StyleRefinement::default().text_ellipsis().text,
        layout: Layout::Clipped,
    }
    .into_any()
}

pub(crate) fn single_line_label(label: Text) -> AnyElement {
    Span {
        child: label.into_any_element(),
        text: StyleRefinement::default().truncate().text,
        layout: Layout::SingleLine,
    }
    .into_any()
}

enum Layout {
    Inline,
    InlineCode,
    Clipped,
    SingleLine,
}

struct Span {
    child: AnyElement,
    text: TextStyleRefinement,
    layout: Layout,
}

impl Span {
    fn with_style(
        &mut self,
        bounds: Bounds<Pixels>,
        window: &mut Window,
        draw: impl FnOnce(&mut AnyElement, &mut Window),
    ) {
        // Plain text captured its runs during layout. GPUI only reads the
        // inherited alignment at paint, which these spans leave unchanged.
        if matches!(self.layout, Layout::Inline) {
            return draw(&mut self.child, window);
        }
        let mask = matches!(self.layout, Layout::Clipped | Layout::SingleLine).then_some(ContentMask { bounds });
        window.with_text_style(Some(self.text.clone()), |window| {
            window.with_content_mask(mask, |window| draw(&mut self.child, window));
        });
    }
}

impl Element for Span {
    type RequestLayoutState = ();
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
    ) -> (LayoutId, ()) {
        let child = window.with_text_style(Some(self.text.clone()), |window| self.child.request_layout(window, cx));
        // A flex row needs a shrinkable box to constrain the text before truncation.
        let height = match self.layout {
            Layout::Inline => return (child, ()),
            Layout::InlineCode => {
                let row = Style {
                    display: Display::Flex,
                    align_items: Some(AlignItems::FlexStart),
                    ..Default::default()
                };
                return (window.request_layout(row, [child], cx), ());
            }
            Layout::Clipped => auto(),
            Layout::SingleLine => window.line_height().into(),
        };
        let mut block = Style::default();
        block.refine(&StyleRefinement::default().min_w_0().h(height).overflow_hidden());
        (window.request_layout(block, [child], cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.with_style(bounds, window, |child, window| {
            child.prepaint(window, cx);
        });
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        _: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        // GPUI lays out text from the top down. Below the clip no glyph
        // can be visible. Keep painting at the other edges, where long
        // words and descenders may extend beyond the layout bounds.
        // Selectable code must finish a drag even after scrolling out of view.
        if !matches!(self.layout, Layout::InlineCode) && bounds.top() >= window.content_mask().bounds.bottom() {
            return;
        }
        self.with_style(bounds, window, |child, window| child.paint(window, cx));
    }
}
