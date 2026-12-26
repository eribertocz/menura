//! Moves of a position in the tokens or the bytes of one SQL text, and of a parenthesis depth.
//!
//! The walkers of a statement index its tokens and its text only through `get`, so a position
//! past the end reads as the end. Every move here saturates instead of overflowing: a position
//! held at `usize::MAX` is past the end like any other, and a move back stops at 0. On a real
//! text no move reaches either bound, so each move is exact.

use std::ops::Range;

/// The position `count` after `position`.
pub(in crate::sql) const fn ahead(position: usize, count: usize) -> usize {
    position.saturating_add(count)
}

/// The position just after `position`.
pub(in crate::sql) const fn next(position: usize) -> usize {
    ahead(position, 1)
}

/// The position `count` before `position`, or 0.
pub(in crate::sql) const fn back(position: usize, count: usize) -> usize {
    position.saturating_sub(count)
}

/// The positions strictly between `open` and `close`, such as the tokens inside parentheses.
pub(in crate::sql) const fn inside(open: usize, close: usize) -> Range<usize> {
    next(open)..close
}

/// The depth inside one more pair of parentheses.
pub(in crate::sql) const fn deeper(depth: usize) -> usize {
    depth.saturating_add(1)
}

#[cfg(test)]
mod tests {
    use super::{ahead, back, deeper, inside, next};

    #[test]
    fn moves_are_exact_within_bounds() {
        assert_eq!(ahead(3, 2), 5);
        assert_eq!(next(3), 4);
        assert_eq!(back(3, 2), 1);
        assert_eq!(inside(3, 7), 4..7);
        assert_eq!(deeper(0), 1);
    }

    #[test]
    fn moves_saturate_at_the_bounds() {
        assert_eq!(next(usize::MAX), usize::MAX);
        assert_eq!(back(1, 2), 0);
        assert_eq!(deeper(usize::MAX), usize::MAX);
    }
}
