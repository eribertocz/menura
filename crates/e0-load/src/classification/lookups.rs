//! The lists classification looks metrics up in, indexed by pointer once per run, so that each
//! lookup costs log n instead of a scan of the model (R13).

use super::input::ClassificationInput;
use super::output::Classification;
use crate::pointer_positions::PointerPositions;
use crate::structure::Structure;

/// The positions, by pointer, of the items of the lists of E0.b to E0.f that classification
/// reads, and of the base metrics classified before the derived and context ones.
#[derive(Debug, Clone, Default)]
pub(super) struct Lookups {
    /// `structure.expressions`.
    pub(super) expressions: PointerPositions,
    /// `input.references.unusable`.
    pub(super) reference_unusable: PointerPositions,
    /// `input.derived.unusable`.
    pub(super) outside_derived: PointerPositions,
    /// `input.typing.unusable`.
    pub(super) typing_unusable: PointerPositions,
    /// `input.derived_typing.unusable`.
    pub(super) derived_typing_unusable: PointerPositions,
    /// `input.derived_typing.elements`.
    pub(super) derived_typed: PointerPositions,
    /// `classification.metrics` before the derived and context metrics are added.
    pub(super) base_metrics: PointerPositions,
    /// `classification.unusable` before the derived and context metrics are added.
    pub(super) base_unusable: PointerPositions,
}

impl Lookups {
    /// The lookups of `structure` and `input`, with the base metrics of `classification`.
    pub(super) fn new(
        structure: &Structure<'_>,
        input: &ClassificationInput<'_>,
        classification: &Classification,
    ) -> Self {
        Self {
            expressions: PointerPositions::of(
                structure
                    .expressions
                    .iter()
                    .map(|expression| &expression.pointer),
            ),
            reference_unusable: PointerPositions::of(
                input
                    .references
                    .unusable
                    .iter()
                    .map(|element| &element.pointer),
            ),
            outside_derived: PointerPositions::of(input.derived.unusable.iter()),
            typing_unusable: PointerPositions::of(
                input.typing.unusable.iter().map(|element| &element.pointer),
            ),
            derived_typing_unusable: PointerPositions::of(
                input
                    .derived_typing
                    .unusable
                    .iter()
                    .map(|element| &element.pointer),
            ),
            derived_typed: PointerPositions::of(
                input
                    .derived_typing
                    .elements
                    .iter()
                    .map(|element| &element.pointer),
            ),
            base_metrics: PointerPositions::of(
                classification.metrics.iter().map(|metric| &metric.pointer),
            ),
            base_unusable: PointerPositions::of(
                classification.unusable.iter().map(|metric| &metric.pointer),
            ),
        }
    }
}
