//! One-based page navigation with bounded work even for large result sets.

use std::ops::Range;

/// A visible page or a consecutive run of omitted pages.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PageItem {
    /// A numbered page.
    Page(usize),
    /// Pages represented by a single menu trigger.
    Ellipsis(Range<usize>),
}

/// A controlled page position. The owner handles requests and loads data.
#[derive(Clone, Copy, Debug)]
pub struct Pagination {
    current: usize,
    total: usize,
}

impl Pagination {
    /// Treat empty results as one page with both navigation buttons disabled.
    pub fn new(current: usize, total: usize) -> Self {
        let total = total.max(1);
        Self {
            current: current.clamp(1, total),
            total,
        }
    }

    /// The page to mark as current.
    pub fn current_page(self) -> usize {
        self.current
    }

    /// The previous page if there is one.
    pub fn previous_page(self) -> Option<usize> {
        (self.current > 1).then_some(self.current - 1)
    }

    /// The next page if there is one.
    pub fn next_page(self) -> Option<usize> {
        (self.current < self.total).then(|| self.current + 1)
    }

    /// Keep both ends and the current neighborhood visible. Small sets have no gaps.
    pub fn items(self) -> impl Iterator<Item = PageItem> {
        use PageItem::{Ellipsis, Page};
        let (start, end) = if self.total <= 5 {
            (2, self.total - 1)
        } else {
            let start = (self.current - 1).clamp(2, self.total - 2);
            let end = self.current.saturating_add(1).clamp(3, self.total - 1);
            (start, end)
        };
        let multiple = self.total > 1;
        multiple
            .then_some(Page(1))
            .into_iter()
            .chain((start > 2).then_some(Ellipsis(2..start)))
            .chain((start..=end).map(Page))
            .chain((end + 1 < self.total).then_some(Ellipsis(end + 1..self.total)))
            .chain(multiple.then_some(Page(self.total)))
    }
}

#[cfg(test)]
mod tests {
    use super::{PageItem, Pagination};

    #[test]
    fn pages_and_gaps_partition_the_result_and_include_the_current_page() {
        for total in 2..80 {
            for current in 0..=total + 1 {
                let pages = Pagination::new(current, total);
                assert!(pages.items().any(|i| i == PageItem::Page(pages.current_page())));
                let indices = pages.items().flat_map(|item| match item {
                    PageItem::Page(i) => i..i + 1,
                    PageItem::Ellipsis(range) => range,
                });
                assert!(indices.eq(1..=total));
                assert!(pages.items().count() <= 7);
            }
        }
    }

    #[test]
    fn empty_and_extreme_pages_have_no_out_of_bounds_neighbors() {
        let empty = Pagination::new(0, 0);
        assert_eq!(
            (empty.current_page(), empty.previous_page(), empty.next_page()),
            (1, None, None)
        );
        assert_eq!(empty.items().count(), 0);
        let last = Pagination::new(usize::MAX, usize::MAX);
        assert_eq!(last.next_page(), None);
        assert_eq!(last.items().last(), Some(PageItem::Page(usize::MAX)));
    }
}
