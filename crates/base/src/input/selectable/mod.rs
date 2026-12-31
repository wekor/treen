//! Read-only selection over GPUI's own text layout.

mod blocks;
mod pointer;
mod scroll;

use super::{
    ClipboardAction, Selection,
    buffer::{Snapshot, grapheme_at},
    keys::Edit,
};
use blocks::{Blocks, Placement, Scope};
use gpui::*;
use pointer::Anchor;
use std::{
    cell::{Cell, RefCell},
    ops::Range,
    rc::Rc,
    sync::Arc,
};

pub(super) const CONTEXT: &str = "TreenSelectableText";

type SecondaryClick = fn(&Entity<TextSelection>, Point<Pixels>, &mut Window, &mut App);

/// Selection of a mounted read-only text block.
pub struct TextSelection {
    id: EntityId,
    view: EntityId,
    blocks: Rc<Blocks>,
    scope: Scope,
    placement: RefCell<Option<Placement>>,
    reuse_layout: Cell<bool>,
    order: Cell<usize>,
    watching_release: Cell<bool>,
    secondary_click: Cell<Option<SecondaryClick>>,
    doc: Snapshot,
    focus: FocusHandle,
    menu: Option<WeakFocusHandle>,
    truncated: bool,
}

impl Drop for TextSelection {
    fn drop(&mut self) {
        self.blocks.unregister(self);
    }
}

impl Focusable for TextSelection {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl TextSelection {
    fn new(text: SharedString, path: &GlobalElementId, window: &Window, cx: &mut Context<Self>) -> Self {
        Self {
            id: cx.entity_id(),
            view: window.current_view(),
            blocks: Blocks::register(window, cx),
            scope: Scope::from_path(path),
            placement: RefCell::default(),
            reuse_layout: Cell::default(),
            order: Cell::default(),
            watching_release: Cell::default(),
            secondary_click: Cell::default(),
            doc: Snapshot {
                text,
                ..Default::default()
            },
            focus: cx.focus_handle().tab_stop(true),
            menu: None,
            truncated: false,
        }
    }

    /// Whether the block has text selected for copying.
    pub fn has_selection(&self) -> bool {
        self.blocks.range(self).is_some() || !self.doc.selection.range().is_empty()
    }

    /// Keep the selection visible while a clipboard menu owns focus and return
    /// whether Copy should be enabled. The menu dispatches [ClipboardAction].
    pub fn prepare_menu(&mut self, menu: &FocusHandle, window: &mut Window, cx: &mut App) -> bool {
        self.blocks.menu(self, menu);
        self.focus.focus(window, cx);
        self.menu = Some(menu.downgrade());
        self.blocks.end_drag();
        self.has_selection()
    }

    fn active(&self, window: &Window) -> bool {
        self.focus.is_focused(window)
            || self
                .menu
                .as_ref()
                .and_then(WeakFocusHandle::upgrade)
                .is_some_and(|menu| menu.is_focused(window))
    }

    fn select(&mut self, selection: Selection, cx: &mut Context<Self>) {
        if self.doc.selection != selection {
            self.doc.selection = selection;
            cx.notify();
            // Invalidate the owning view, including when GPUI has cached it.
            App::notify(cx, self.view);
        }
    }

    fn keyboard_selection(&mut self, selection: Selection, window: &mut Window, cx: &mut Context<Self>) {
        self.blocks.clear(window);
        self.blocks.end_drag();
        self.blocks.anchor.set(Some(Anchor {
            id: self.id,
            unit: pointer::Unit::Character,
            initial: Selection::at(selection.anchor),
        }));
        self.select(selection, cx);
    }

    fn clipboard(&mut self, action: &ClipboardAction, window: &mut Window, cx: &mut Context<Self>) {
        let range = self.doc.selection.range();
        match action {
            ClipboardAction::Copy => {
                let text = self
                    .blocks
                    .copy(self, cx)
                    .unwrap_or_else(|| self.doc.text[range].to_owned());
                if text.is_empty() {
                    cx.propagate();
                } else {
                    cx.write_to_clipboard(ClipboardItem::new_string(text));
                }
            }
            ClipboardAction::SelectAll => self.keyboard_selection(
                Selection {
                    anchor: 0,
                    head: self.doc.text.len(),
                },
                window,
                cx,
            ),
            _ => cx.propagate(),
        }
    }

    fn key(&mut self, action: &Edit, window: &mut Window, cx: &mut Context<Self>) {
        let selection = self.doc.selection;
        match *action {
            Edit::Move {
                unit,
                forward,
                extend: true,
            } if !self.truncated => {
                let head = self.doc.target(unit, forward);
                self.keyboard_selection(Selection { head, ..selection }, window, cx);
            }
            Edit::Cancel if self.blocks.dragging_from(self) || self.has_selection() => {
                self.blocks.clear(window);
                self.blocks.forget(self);
                self.select(Selection::at(selection.head), cx);
            }
            _ => cx.propagate(),
        }
    }
}

// GPUI hit tests are relative to the left of each visual row. Use the same
// wrap boundaries and alignment offset for pointer input and the highlight.
enum Lines {
    Text(TextLayout),
    Single(Arc<LineLayout>),
    Wrapped(Arc<WrappedLineLayout>),
}

struct Layout {
    lines: Lines,
    bounds: Bounds<Pixels>,
    height: Pixels,
    align: TextAlign,
}

impl Lines {
    // Borrow GPUI's shaped lines only when a pointer or selection needs
    // them. An unwrapped line needs no extra heap object on each redraw.
    fn with_lines<R>(&self, f: impl FnOnce(&mut dyn Iterator<Item = &WrappedLineLayout>) -> R) -> R {
        match self {
            Self::Text(text) => f(&mut text.line_layouts().iter().map(AsRef::as_ref)),
            Self::Wrapped(line) => f(&mut std::iter::once(line.as_ref())),
            Self::Single(line) => {
                let line = WrappedLineLayout {
                    unwrapped_layout: line.clone(),
                    ..Default::default()
                };
                f(&mut std::iter::once(&line))
            }
        }
    }
}

impl Layout {
    fn row(&self, line: &WrappedLineLayout, row: usize) -> (Range<usize>, Range<Pixels>, Pixels) {
        let boundary = |index: usize| {
            let b = &line.wrap_boundaries[index];
            let glyph = &line.runs()[b.run_ix].glyphs[b.glyph_ix];
            (glyph.index, glyph.position.x)
        };
        let (start, left) = row.checked_sub(1).map_or((0, px(0.)), boundary);
        let (end, right) = if row < line.wrap_boundaries.len() {
            boundary(row)
        } else {
            (line.len(), line.unwrapped_layout.width)
        };
        let space = self.bounds.size.width - (right - left);
        let inset = match self.align {
            TextAlign::Left => px(0.),
            TextAlign::Center => space / 2.,
            TextAlign::Right => space,
        };
        (start..end, left..right, inset)
    }

    fn index_at(&self, position: Point<Pixels>, text: &str, nearest: bool) -> usize {
        let mut local = position - self.bounds.origin;
        if local.y < px(0.) {
            return 0;
        }
        let height = self.height;
        let mut offset = 0;
        self.lines.with_lines(|lines| {
            for line in lines {
                let size = line.size(height);
                if local.y < size.height {
                    let row = ((local.y / height) as usize).min(line.wrap_boundaries.len());
                    let (_, x, inset) = self.row(line, row);
                    local.x -= inset;
                    let hit = line.index_for_position(local, height);
                    let index = hit.unwrap_or_else(|i| i);
                    let index = text.floor_char_boundary(offset + index);
                    if !nearest {
                        return index;
                    }
                    let mut cursor = grapheme_at(text, index);
                    let start = cursor.cur_cursor();
                    // Drags use the whole grapheme's midpoint, including the last glyph.
                    if hit.is_ok()
                        && let Some(end) = cursor.next_boundary(text, 0).unwrap()
                    {
                        let left = line.unwrapped_layout.x_for_index(start.saturating_sub(offset));
                        let right = line.unwrapped_layout.x_for_index(end - offset);
                        if local.x + x.start > (left + right) / 2. {
                            return end;
                        }
                    }
                    return start;
                }
                offset += line.len() + 1;
                local.y -= size.height;
            }
            text.len()
        })
    }

    fn paint(&self, range: Range<usize>, color: Hsla, window: &mut Window) {
        let bounds = self.bounds;
        let height = self.height;
        let mut top = bounds.top();
        let mut offset = 0;
        let clip = window.content_mask().bounds;
        self.lines.with_lines(|lines| {
            for line in lines {
                if offset >= range.end || top >= clip.bottom() {
                    break;
                }
                for row in 0..=line.wrap_boundaries.len() {
                    let (bytes, x, inset) = self.row(line, row);
                    let from = range.start.max(offset + bytes.start);
                    let to = range.end.min(offset + bytes.end);
                    if from < to && top + height > clip.top() && top < clip.bottom() {
                        let left = bounds.left() + inset - x.start;
                        let start = if from == offset + bytes.start {
                            x.start
                        } else {
                            line.unwrapped_layout.x_for_index(from - offset)
                        };
                        let end = if to == offset + bytes.end {
                            x.end
                        } else {
                            line.unwrapped_layout.x_for_index(to - offset)
                        };
                        window.paint_quad(fill(
                            Bounds::new(point(left + start, top), size(end - start, height)),
                            color,
                        ));
                    }
                    top += height;
                }
                offset += line.len() + 1;
            }
        });
    }
}

/// Mount one selectable text block with a stable ID. Selection follows the text across
/// reflow and is reset when the source changes. No text input handler is installed.
pub fn selectable_text(
    id: ElementId,
    text: SharedString,
    selection_color: Hsla,
    window: &mut Window,
    cx: &mut App,
) -> (Stateful<Div>, Entity<TextSelection>) {
    selectable_text_with_highlights(id, text, Vec::new(), selection_color, window, cx)
}

/// Use the highlighted text's own layout for hit testing and copy the original UTF-8 bytes.
/// Ranges follow [`StyledText::with_highlights`].
pub fn selectable_text_with_highlights(
    id: ElementId,
    text: SharedString,
    highlights: Vec<(Range<usize>, HighlightStyle)>,
    selection_color: Hsla,
    window: &mut Window,
    cx: &mut App,
) -> (Stateful<Div>, Entity<TextSelection>) {
    let (root, state) = SelectableLine::mount(id, text.clone(), window, cx);
    let mut label = StyledText::new(text);
    if !highlights.is_empty() {
        label = label.with_highlights(highlights);
    }
    let label = SelectionLabel {
        label,
        state: state.clone(),
        color: selection_color,
    };
    let clipboard = state.clone();
    (
        root.on_action(move |action: &ClipboardAction, w, cx| clipboard.update(cx, |s, cx| s.clipboard(action, w, cx)))
            .child(label),
        state,
    )
}

// Use GPUI's frame arena for the shared tab stop's interactivity. A Div here
// supplies the storage only. Each label still has its own focus and hitbox.
struct TabStop(Div);

impl InteractiveElement for &mut TabStop {
    fn interactivity(&mut self) -> &mut Interactivity {
        self.0.interactivity()
    }
}

/// Focus registration for a line that supplies its own layout and hitbox.
#[doc(hidden)]
pub struct LineTarget(Target);

enum Target {
    Label(Stateful<Div>),
    Tab(Rc<RefCell<TabStop>>),
}

impl LineTarget {
    /// Share the selection hitbox with a secondary click handler for this draw.
    pub fn on_secondary_click(block: &TextSelection, callback: SecondaryClick) {
        block.secondary_click.set(Some(callback));
    }

    /// Keep independent focus and selection, sharing only the tab registration helper.
    pub fn mount(
        id: ElementId,
        text: SharedString,
        window: &mut Window,
        cx: &mut App,
    ) -> (Self, Entity<TextSelection>) {
        let state = SelectableLine::state(id.clone(), &text, window, cx);
        let current = state.read(cx);
        let target = if current.focus.is_focused(window) || window.is_a11y_active() || window.is_inspector_picking(cx) {
            Target::Label(SelectableLine::label(id, text, &state, window, cx))
        } else {
            // The elements being drawn own the helper. The window keeps no
            // strong reference to the last registered focus after that draw.
            let mut slot = current.blocks.tab.borrow_mut();
            let tab = slot.upgrade().unwrap_or_else(|| {
                let tab = Rc::new(RefCell::new(TabStop(div())));
                *slot = Rc::downgrade(&tab);
                tab
            });
            Target::Tab(tab)
        };
        (Self(target), state)
    }

    /// The label supplies accessibility metadata and inspector information.
    pub fn label(&self) -> Option<&Stateful<Div>> {
        match &self.0 {
            Target::Label(root) => Some(root),
            Target::Tab(_) => None,
        }
    }

    /// Register the focus ID and text hitbox on this dispatch node.
    pub fn prepaint(
        &mut self,
        state: &Entity<TextSelection>,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut App,
    ) -> Hitbox {
        match &mut self.0 {
            Target::Label(root) => root
                .interactivity()
                .prepaint(id, inspector, bounds, bounds.size, window, cx, |_, _, hitbox, _, _| {
                    hitbox
                })
                .expect("a focusable label has a hitbox"),
            Target::Tab(_) => {
                window.set_focus_handle(&state.read(cx).focus, cx);
                window.insert_hitbox(bounds, HitboxBehavior::Normal)
            }
        }
    }

    /// Insert this handle in the current tab group. Selection handles pointer focus.
    pub fn paint(
        &mut self,
        state: &Entity<TextSelection>,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut App,
    ) {
        match &mut self.0 {
            Target::Label(root) => root
                .interactivity()
                .paint(id, inspector, bounds, None, window, cx, |_, _, _| {}),
            Target::Tab(shared) => {
                let mut tab = shared.borrow_mut();
                (&mut *tab).track_focus(&state.read(cx).focus);
                tab.0
                    .interactivity()
                    .paint(None, None, bounds, None, window, cx, |_, _, _| {});
            }
        }
    }
}

/// The layout of a single source line already shaped by Treen UI.
#[doc(hidden)]
pub struct SelectableLine<'a> {
    /// Natural glyph positions before soft wrapping.
    pub unwrapped: &'a Arc<LineLayout>,
    /// The decorated line used for painting when the column wraps.
    pub wrapped: Option<&'a WrappedLine>,
    /// Height of each visual row.
    pub height: Pixels,
    /// Alignment within the text hitbox.
    pub align: TextAlign,
}

impl SelectableLine<'_> {
    /// Retain the same selection and focus when switching between a line and a rich label.
    pub fn mount(
        id: ElementId,
        text: SharedString,
        window: &mut Window,
        cx: &mut App,
    ) -> (Stateful<Div>, Entity<TextSelection>) {
        let state = Self::state(id.clone(), &text, window, cx);
        (Self::label(id, text, &state, window, cx), state)
    }

    fn state(id: ElementId, text: &SharedString, window: &mut Window, cx: &mut App) -> Entity<TextSelection> {
        // The element path identifies both the block and its enclosing panel.
        // Selection changes notify the view directly, saving an observer per block.
        let state = window.with_global_id(id, |path, window| {
            window.with_element_state(path, |state: Option<Entity<TextSelection>>, window| {
                let state = state.unwrap_or_else(|| cx.new(|cx| TextSelection::new(text.clone(), path, window, cx)));
                (state.clone(), state)
            })
        });
        let mut current = state.read(cx);
        let mut refresh = current.blocks.clear_unfocused(window);
        if current.doc.text != *text
            || ((current.blocks.anchored_at(current) || current.doc.selection != Selection::default())
                && !current.active(window))
        {
            state.update(cx, |s, _| {
                if s.doc.text != *text {
                    refresh |= s.blocks.invalidate(s);
                    s.placement.take();
                    s.reuse_layout.set(false);
                } else {
                    s.blocks.forget(s);
                }
                s.doc = Snapshot {
                    text: text.clone(),
                    ..Default::default()
                };
            });
            current = state.read(cx);
        }
        // The same ID may next belong to a Base label without a menu.
        current.secondary_click.set(None);
        current.blocks.listener_view.set(None);
        if refresh {
            refresh_after_draw(window, cx);
        }
        state
    }

    fn label(
        id: ElementId,
        text: SharedString,
        state: &Entity<TextSelection>,
        window: &Window,
        cx: &App,
    ) -> Stateful<Div> {
        let focus = &state.read(cx).focus;
        let mut element = div().id(id).role(Role::Label).aria_value(text).track_focus(focus);
        // GPUI redraws after focus changes before resolving keystrokes.
        if focus.is_focused(window) {
            let keys = state.clone();
            let mut context = KeyContext::default();
            context.add(CONTEXT);
            element = element
                .key_context(context)
                .on_action(move |key: &Edit, w, cx| keys.update(cx, |s, cx| s.key(key, w, cx)));
        }
        element
    }

    /// Register the text target and paint the selection before its glyphs.
    pub fn paint(self, state: &Entity<TextSelection>, color: Hsla, hitbox: &Hitbox, window: &mut Window, cx: &mut App) {
        // Direct clipboard commands can arrive between a press and the
        // next redraw. Bind them on the same dispatch node as the hitbox.
        let clipboard = state.clone();
        window.on_action(
            std::any::TypeId::of::<ClipboardAction>(),
            move |action, phase, window, cx| {
                if phase.bubble() {
                    clipboard.update(cx, |s, cx| s.clipboard(action.downcast_ref().unwrap(), window, cx));
                }
            },
        );
        let lines = match self.wrapped {
            Some(line) => Lines::Wrapped(Arc::clone(line)),
            None => Lines::Single(self.unwrapped.clone()),
        };
        let layout = Layout {
            lines,
            bounds: hitbox.bounds,
            height: self.height,
            align: self.align,
        };
        TextSelection::paint_selection(state, layout, None, color, hitbox, window, cx);
    }
}

// Paint the selection behind the glyphs in the same layout slot. StyledText
// still owns shaping, wrapping, highlights and the hit-test coordinates.
struct SelectionLabel {
    label: StyledText,
    state: Entity<TextSelection>,
    color: Hsla,
}

impl Element for SelectionLabel {
    type RequestLayoutState = ();
    type PrepaintState = Hitbox;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let current = self.state.read(cx);
        // GPUI's first copy trims spare capacity from the decoration runs.
        // On later redraws release our handle so it can move those lines.
        if current.reuse_layout.get() {
            current.placement.take();
        } else if current.placement.borrow().is_some() {
            current.reuse_layout.set(true);
        }
        self.label.request_layout(id, inspector, window, cx)
    }

    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        state: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Hitbox {
        self.label.prepaint(id, inspector, bounds, state, window, cx);
        window.insert_hitbox(bounds, HitboxBehavior::Normal)
    }

    fn paint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        request: &mut (),
        hitbox: &mut Hitbox,
        window: &mut Window,
        cx: &mut App,
    ) {
        // Read the final inherited style, including alignment and truncation
        // applied by containers around this label.
        let style = window.text_style();
        let text = self.label.layout();
        let layout = Layout {
            lines: Lines::Text(text.clone()),
            align: style.text_align,
            bounds: text.bounds(),
            height: text.line_height(),
        };
        let visible_len = if style.text_overflow.is_some() || style.line_clamp.is_some() {
            let source = &self.state.read(cx).doc.text;
            (text.len() != source.len() || text.text() != *source).then(|| text.len())
        } else {
            None
        };
        TextSelection::paint_selection(&self.state, layout, visible_len, self.color, hitbox, window, cx);
        // Keep the layout and drag listeners for offscreen blocks. Below the
        // clip no glyph is visible, so skip GPUI's per-glyph paint traversal.
        if bounds.top() < window.content_mask().bounds.bottom() {
            self.label.paint(id, inspector, bounds, request, &mut (), window, cx);
        }
    }
}

impl TextSelection {
    fn paint_selection(
        state: &Entity<Self>,
        layout: Layout,
        visible_len: Option<usize>,
        color: Hsla,
        hitbox: &Hitbox,
        window: &mut Window,
        cx: &mut App,
    ) {
        let truncated = visible_len.is_some();
        // Ellipses can replace arbitrary source bytes. Preserve Select All
        // across a resize, but never map a partial range onto different text.
        let mut current = state.read(cx);
        if current.truncated != truncated {
            state.update(cx, |s, cx| {
                if s.blocks.invalidate(s) {
                    refresh_after_draw(window, cx);
                }
                s.truncated = truncated;
                if truncated && s.doc.selection.range() != (0..s.doc.text.len()) {
                    s.doc.selection = Selection::default();
                }
            });
            current = state.read(cx);
        }
        let shared = current.blocks.range(current);
        // GPUI releases unmounted elements after paint. Only labels that have
        // shared a selection can leave highlights behind in another view.
        if shared.is_some() && !current.watching_release.replace(true) {
            cx.observe_release_in(state, window, |block, window, _| {
                if block.blocks.range(block).is_some() {
                    block.blocks.clear(window);
                }
            })
            .detach();
        }
        let range = shared.unwrap_or_else(|| current.doc.selection.range());
        if !range.is_empty() {
            layout.paint(visible_len.map_or(range, |len| 0..len), color, window);
        }
        if !cx.has_active_drag() {
            window.set_cursor_style(CursorStyle::IBeam, hitbox);
        }
        current.placement.replace(Some(Placement {
            layout,
            hitbox: hitbox.clone(),
        }));
        Self::bind_pointer(state, &current.blocks, window);
    }
}

// GPUI ignores refresh() during draw. Cached siblings may have already
// painted the old range, so refresh once the current frame completes.
fn refresh_after_draw(window: &Window, cx: &mut App) {
    window.defer(cx, |window, _| window.refresh());
}
