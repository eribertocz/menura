//! The blocks the preparer rewrites before it prepares them: a block with window functions
//! (SQN-6.6) and a block with ordinary aggregates (SQN-4.5).

use menura_representations::columns::OutputColumn;
use menura_representations::query_tree::QueryDimensionKind;

use super::types::VirtualKind;
use super::{Prepared, Preparer, raw, windows};
use crate::error::{BindCode, BindDiagnostic, BindError};

impl Preparer<'_> {
    /// The prepared block that `rewrite` gives a block with ordinary aggregates, with the
    /// metrics of its value block (SQN-4.5).
    pub(super) fn rewritten(&mut self, rewrite: raw::RawRewrite) -> Result<Prepared, BindError> {
        let mut prepared = self.prepared(&rewrite.tree)?;
        let values = prepared
            .relations
            .iter_mut()
            .find(|relation| relation.kind == VirtualKind::RawRows);
        if let Some(values) = values
            && !rewrite.metrics.is_empty()
        {
            values.metrics = rewrite.metrics;
        }
        Ok(prepared)
    }

    /// The prepared block that `rewrite` gives a block with window functions, its relation
    /// computing them (SQN-6.6).
    pub(super) fn with_windows(
        &mut self,
        rewrite: windows::WindowRewrite,
    ) -> Result<Prepared, BindError> {
        let mut prepared = self.prepared(&rewrite.tree)?;
        let relation = prepared
            .relations
            .iter_mut()
            .find(|relation| matches!(relation.kind, VirtualKind::Windows(_)));
        if let Some(relation) = relation {
            relation.kind = VirtualKind::Windows(rewrite.windows);
        }
        Ok(prepared)
    }
}

/// `E_METRIC_IN_DIMENSIONS` for a metric or measure column that an ordinary aggregate reads:
/// the first measure column of `values`, the block of its arguments (SQN-4.1, E2-5 row 4).
pub(super) fn check_aggregated_values(values: &Prepared) -> Result<(), BindError> {
    let position = values.measures.iter().position(|measure| *measure);
    let column = position.and_then(|position| values.block.columns.get(position));
    let Some(OutputColumn::Dimension(dimension)) = column else {
        return Ok(());
    };
    let written = match &dimension.kind {
        QueryDimensionKind::Field { reference } => crate::names::written_reference(reference),
        QueryDimensionKind::Expression(_) => String::new(),
    };
    Err(BindDiagnostic::new(
        BindCode::MetricInDimensions,
        format!(
            "`{written}` is a metric or a measure column inside an ordinary aggregate; \
             aggregate it with AGG(…)"
        ),
        &dimension.origin,
    )
    .into())
}
