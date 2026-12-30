use super::LayoutDirection;
use gpui::*;

/// A navigation request independent of the physical key or orientation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// The preceding enabled item.
    Previous,
    /// The following enabled item.
    Next,
    /// The first enabled item.
    First,
    /// The last enabled item.
    Last,
}

impl Step {
    /// Move among tabs or menu entries, skipping unavailable rows and wrapping at either end.
    /// A missing or stale cursor starts at the first item when moving forward and the last in reverse.
    pub fn cycle(self, len: usize, current: Option<usize>, mut enabled: impl FnMut(usize) -> bool) -> Option<usize> {
        let cursor = current.filter(|&i| i < len);
        match self {
            Self::First => (0..len).find(|&i| enabled(i)),
            Self::Last => (0..len).rev().find(|&i| enabled(i)),
            Self::Next => {
                let start = cursor.map_or(0, |i| i + 1);
                (start..len).chain(0..start).find(|&i| enabled(i))
            }
            Self::Previous => {
                let end = cursor.unwrap_or(len);
                (0..end).rev().chain((end..len).rev()).find(|&i| enabled(i))
            }
        }
    }

    /// Move through filtered options without wrapping. An empty list has no active row.
    pub fn bounded(self, len: usize, current: Option<usize>) -> Option<usize> {
        let last = len.checked_sub(1)?;
        let index = current.filter(|&i| i < len);
        Some(match self {
            Self::First => 0,
            Self::Last => last,
            Self::Next => index.map_or(0, |i| (i + 1).min(last)),
            Self::Previous => index.unwrap_or_default().saturating_sub(1),
        })
    }
}

// The group owns focus, selection and event propagation. Only translate
// navigation keys that have not already been handled by another control.
#[derive(Clone, Copy)]
pub(crate) enum ArrowKeys {
    Horizontal,
    Vertical,
    Both,
}

impl ArrowKeys {
    // Splitters track physical coordinates, even when ordered controls run right to left.
    pub(crate) fn step(self, event: &KeyDownEvent, window: &Window) -> Option<Step> {
        self.step_in(event, window, LayoutDirection::Ltr)
    }

    pub(crate) fn step_in(self, event: &KeyDownEvent, window: &Window, direction: LayoutDirection) -> Option<Step> {
        if event.keystroke.modifiers.modified() || window.default_prevented() {
            return None;
        }

        use ArrowKeys::*;
        match (self, event.keystroke.key.as_str()) {
            (Horizontal | Both, key @ ("left" | "right")) => {
                let forward = (key == "left") == direction.is_rtl();
                Some(if forward { Step::Next } else { Step::Previous })
            }
            (Vertical | Both, "up") => Some(Step::Previous),
            (Vertical | Both, "down") => Some(Step::Next),
            (_, "home") => Some(Step::First),
            (_, "end") => Some(Step::Last),
            _ => None,
        }
    }
}

pub(crate) struct FocusTarget {
    pub(crate) index: usize,
    pub(crate) focus: FocusHandle,
    pub(crate) disabled: bool,
}

pub(crate) fn vertical_navigation(
    root: Stateful<Div>,
    targets: impl AsRef<[FocusTarget]> + 'static,
    reveal: impl Fn(usize) + 'static,
) -> Stateful<Div> {
    root.on_key_down(move |event, window, cx| {
        let Some(step) = ArrowKeys::Vertical.step(event, window) else {
            return;
        };
        let targets = targets.as_ref();
        let Some(current) = targets.iter().position(|row| row.focus.is_focused(window)) else {
            return;
        };
        if let Some(next) = step.cycle(targets.len(), Some(current), |i| !targets[i].disabled) {
            let target = &targets[next];
            if next == current {
                // Home or End can target a row the user scrolled out of view.
                reveal(target.index);
                window.refresh();
            } else {
                target.focus.focus(window, cx);
            }
            window.prevent_default();
            cx.stop_propagation();
        }
    })
}

#[cfg(test)]
mod tests {
    use super::Step::*;

    #[test]
    fn cycling_never_returns_a_disabled_or_stale_index() {
        for len in 0..=6 {
            for mask in 0..1 << len {
                let enabled = |i| mask & (1 << i) != 0;
                let rows: Vec<usize> = (0..len).filter(|&i| enabled(i)).collect();
                for cursor in (0..=len).map(Some).chain([None, Some(usize::MAX)]) {
                    let valid = cursor.filter(|&i| i < len);
                    let next = rows.iter().find(|&&i| valid.is_none_or(|c| i > c)).or(rows.first());
                    let prev = rows
                        .iter()
                        .rev()
                        .find(|&&i| valid.is_none_or(|c| i < c))
                        .or(rows.last());
                    assert_eq!(Next.cycle(len, cursor, enabled), next.copied());
                    assert_eq!(Previous.cycle(len, cursor, enabled), prev.copied());
                    assert_eq!(First.cycle(len, cursor, enabled), rows.first().copied());
                    assert_eq!(Last.cycle(len, cursor, enabled), rows.last().copied());
                }
            }
        }
    }

    #[test]
    fn filtered_lists_stop_at_the_edges() {
        for step in [First, Last, Previous, Next] {
            assert_eq!(step.bounded(0, Some(0)), None);
            assert_eq!(step.bounded(1, None), Some(0));
        }
        assert_eq!(Next.bounded(4, Some(3)), Some(3));
        assert_eq!(Previous.bounded(4, Some(0)), Some(0));
        assert_eq!(Next.bounded(4, Some(usize::MAX)), Some(0));
        assert_eq!(Last.bounded(4, None), Some(3));
    }
}
