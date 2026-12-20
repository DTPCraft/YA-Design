//! Graph's layouts of the kind presentation apps keep in their diagram galleries, laid out by YA!
//! Design's own engine: lists, processes, cycles, relations, matrices and their variants (the
//! diagram's `variant` picks one of a kind's layouts).

use super::*;

/// Whether the root of this kind is a title set larger than its items.
pub(super) fn title_root(_d: &Diagram, _depth: u32) -> bool {
    false
}

/// Whether a node's first line is a heading in this kind.
pub(super) fn heading(_d: &Diagram, _depth: u32) -> bool {
    false
}

/// Whether a node's text keeps to the left in this kind.
pub(super) fn left_text(_d: &Diagram, _depth: u32) -> bool {
    false
}
