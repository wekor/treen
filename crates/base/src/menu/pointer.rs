//! Pointer travel and hover lifetimes are independent of the keyboard highlight.

use std::time::Duration;

use gpui::{Bounds, ClickEvent, Pixels, Point, Task, px};

use super::{MenuEffect, MenuLevel, MenuPanel, MenuState};

const HOVER_DELAY: Duration = Duration::from_millis(100);
const GRACE: Duration = Duration::from_millis(300);

/// Whether a pointer leaving a trigger is still travelling toward its submenu.
/// Use the painted panel to account for a flip at the window edge.
pub(super) fn moving_toward_submenu(
    panel: Bounds<Pixels>,
    exit: Point<Pixels>,
    from: Point<Pixels>,
    to: Point<Pixels>,
) -> bool {
    // Allow a little vertical movement even at the tip of the triangle.
    let tolerance = px(5.);
    let (tip, edge) = if panel.left() > exit.x && to.x > from.x {
        (exit.x - tolerance, panel.left())
    } else if panel.right() < exit.x && to.x < from.x {
        (exit.x + tolerance, panel.right())
    } else {
        return false;
    };
    let progress = (to.x - tip) / (edge - tip);
    let boundary = |y: Pixels| exit.y + (y - exit.y) * progress;
    (0. ..=1.).contains(&progress) && (boundary(panel.top())..=boundary(panel.bottom())).contains(&to.y)
}

#[derive(Default)]
pub(super) struct Pointer {
    target: Option<(usize, usize)>,
    position: Point<Pixels>,
    // Last position on the trigger while travelling across other rows.
    exit: Option<Point<Pixels>>,
    pending: Option<Task<()>>,
}

impl<P> MenuLevel<P> {
    // GPUI stores row bounds before applying the scroll offset.
    fn row_at(&self, position: Point<Pixels>) -> Option<usize> {
        if !self.scroll.bounds().contains(&position) {
            return None;
        }
        let at = position - self.scroll.offset();
        (self.scroll.top_item()..=self.scroll.bottom_item())
            .find(|&ix| self.scroll.bounds_for_item(ix).is_some_and(|row| row.contains(&at)))
    }
}

impl<P: MenuPanel> MenuState<P> {
    /// Remember the original row so releasing after a scroll cannot run another command.
    pub fn press(&mut self, depth: usize, position: Point<Pixels>) {
        if let Some(level) = self.levels.get_mut(depth) {
            level.pressed = level.row_at(position);
        }
    }

    /// Activate a pointer click. Keyboard and accessibility actions identify their own rows.
    pub fn click(&mut self, depth: usize, event: &ClickEvent) -> MenuEffect {
        if self.dismissed || matches!(event, ClickEvent::Keyboard(_)) {
            return MenuEffect::None;
        }
        let Some(level) = self.levels.get_mut(depth) else {
            return MenuEffect::None;
        };
        let pressed = level.pressed.take();
        let Some(ix) = level.row_at(event.position()) else {
            return MenuEffect::None;
        };
        if matches!(event, ClickEvent::Mouse(_)) && pressed != Some(ix) {
            return MenuEffect::None;
        }
        self.pointer = Pointer {
            target: Some((depth, ix)),
            position: event.position(),
            ..Default::default()
        };
        match self.activate(depth, ix, false) {
            MenuEffect::None => self.select_under_pointer(depth, ix),
            effect => effect,
        }
    }

    /// Cancel pending hover work when leaving its panel.
    pub fn leave_panel(&mut self, depth: usize) {
        if self.pointer.target.is_some_and(|(panel, _)| panel == depth) {
            self.pointer = Pointer::default();
        }
    }

    /// Update the pointed row. The view supplies padding around the measured scroll area.
    pub fn hover(&mut self, depth: usize, at: Point<Pixels>, padding: Pixels) -> MenuEffect {
        if self.dismissed || depth >= self.levels.len() {
            return MenuEffect::None;
        }
        let Some(ix) = self.levels[depth].row_at(at) else {
            self.leave_panel(depth);
            return MenuEffect::None;
        };
        let previous = self.pointer.target.replace((depth, ix));
        let from = std::mem::replace(&mut self.pointer.position, at);
        if previous == Some((depth, ix)) && (self.pointer.exit.is_none() || from == at) {
            return MenuEffect::None;
        }
        if let Some(open) = self.levels[depth].open
            && open != ix
            && self.active == depth
            && let Some(exit) = self
                .pointer
                .exit
                .or_else(|| (previous == Some((depth, open))).then_some(from))
        {
            let panel = self.levels[depth + 1].scroll.bounds().dilate(padding);
            if moving_toward_submenu(panel, exit, from, at) {
                // Crossing more rows changes the eventual target, not the deadline.
                if self.pointer.exit.replace(exit).is_none() {
                    return MenuEffect::Wait(GRACE);
                }
                return MenuEffect::None;
            }
        }
        self.select_under_pointer(depth, ix)
    }

    fn select_under_pointer(&mut self, depth: usize, index: usize) -> MenuEffect {
        self.pointer.pending = None;
        self.pointer.exit = None;
        self.active = depth;
        for ancestor in &mut self.levels[..depth] {
            ancestor.selected = ancestor.open;
        }
        if self.levels[depth].open.is_some() {
            self.close_from(depth + 1);
            self.levels[depth + 1].selected = None;
        }
        let level = &mut self.levels[depth];
        level.typeahead.clear();
        let row = level.panel.row(index);
        level.selected = row.as_ref().map(|_| index);
        if level.open != Some(index) && (level.open.is_some() || row.is_some_and(|row| row.submenu)) {
            MenuEffect::Wait(HOVER_DELAY)
        } else {
            MenuEffect::Redraw
        }
    }

    /// Retain a scheduled hover check until movement, keyboard input or dismissal cancels it.
    pub fn track_hover(&mut self, task: Task<()>) {
        self.pointer.pending = Some(task);
    }

    /// Recheck the row after a delay. It may have scrolled out from under the pointer.
    pub fn hover_elapsed(&mut self, at: Point<Pixels>) -> MenuEffect {
        let Some((depth, index)) = self.pointer.target else {
            return MenuEffect::None;
        };
        let Some(level) = self.levels.get(depth) else {
            return MenuEffect::None;
        };
        if level.row_at(at) != Some(index) {
            self.leave_panel(depth);
            return MenuEffect::None;
        }
        if self.pointer.exit.is_some() {
            self.select_under_pointer(depth, index)
        } else if level.panel.row(index).is_some_and(|row| row.submenu) {
            MenuEffect::Open {
                depth,
                index,
                enter: false,
            }
        } else {
            self.close_from(depth);
            MenuEffect::Redraw
        }
    }
}
