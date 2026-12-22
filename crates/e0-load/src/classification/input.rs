//! What classification reads from the substages before it, and the query error each of them
//! records for a metric it made unusable.

use super::lookups::Lookups;
use super::output::QueryError;
use crate::expressions::{ExpressionPlace, parse_element_expression};
use crate::extensions::{ExtensionCode, Extensions};
use crate::pointer::JsonPointer;
use crate::pointer_positions::PointerPositions;
use crate::references::References;
use crate::references::context::ContextMetrics;
use crate::references::derived::DerivedMetrics;
use crate::structure::{CompiledVariant, ElementExpression, Structure};
use crate::typing::Typing;

/// The results of E0.c to E0.f that classification reads.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ClassificationInput<'earlier> {
    /// The extensions E0.c validated: additivity declarations, and the metrics marked
    /// `derived` or `context`.
    pub extensions: &'earlier Extensions,
    /// The elements E0.d made unusable.
    pub references: &'earlier References,
    /// The derived metrics E0.d found, with their inputs, and the metrics `E0C-37` makes
    /// unusable.
    pub derived: &'earlier DerivedMetrics,
    /// The context metrics E0.d found, with their bases.
    pub context: &'earlier ContextMetrics,
    /// The types E0.f found for the fields and the other metrics, and the elements it made
    /// unusable.
    pub typing: &'earlier Typing,
    /// The types E0.f found for the derived and context metrics, and the derived metrics it
    /// made unusable.
    pub derived_typing: &'earlier Typing,
}

impl ClassificationInput<'_> {
    /// The query error of the metric at `pointer` when a substage before E0.g made it unusable,
    /// looked up in substage order: its expression (E0.b, then parsing), its references (E0.d),
    /// `E0C-37`, then typing (E0.f).
    pub(super) fn earlier_error(
        &self,
        structure: &Structure<'_>,
        lookups: &Lookups,
        pointer: &JsonPointer,
    ) -> Option<QueryError> {
        if let Some(expression) = lookups
            .expressions
            .position(pointer)
            .and_then(|position| structure.expressions.get(position))
            && let Some(error) = expression_error(expression)
        {
            return Some(error);
        }
        if let Some(element) = lookups
            .reference_unusable
            .position(pointer)
            .and_then(|position| self.references.unusable.get(position))
        {
            return Some(QueryError::Reference(element.query_error));
        }
        if lookups.outside_derived.position(pointer).is_some() {
            return Some(QueryError::Extension(
                ExtensionCode::AggregateOutsideDerived,
            ));
        }
        let typing = |typing: &Typing, positions: &PointerPositions| {
            positions
                .position(pointer)
                .and_then(|position| typing.unusable.get(position))
                .map(|element| QueryError::Typing(element.query_error))
        };
        typing(self.typing, &lookups.typing_unusable)
            .or_else(|| typing(self.derived_typing, &lookups.derived_typing_unusable))
    }
}

/// The query error of an element whose expression cannot be used: no single `ANSI_SQL`
/// variant or an unknown `datatype` (E0.b), or an expression that does not parse.
fn expression_error(expression: &ElementExpression<'_>) -> Option<QueryError> {
    if let Some(code) = expression.query_error() {
        return Some(QueryError::Structure(code));
    }
    let text = match expression.variant {
        CompiledVariant::AnsiSql(text) | CompiledVariant::OssieSql2026(text) => text,
        CompiledVariant::Unusable => return None,
    };
    parse_element_expression(text, ExpressionPlace::Metric)
        .err()
        .map(|diagnostic| QueryError::Expression(diagnostic.code))
}
