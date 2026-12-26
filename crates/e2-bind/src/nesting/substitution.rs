//! The substitution of a pass-through relation into the block that reads it (SQN-3.3), and
//! the checks of SQN-3.2 and SQN-3.4 it makes.

use menura_contracts::normalize_unquoted_identifier;
use menura_model::expression::{Expression, Identifier, Reference};
use menura_representations::columns::OutputColumn;
use menura_representations::origin::QueryLocation;
use menura_representations::query_tree::QueryDimensionKind;

use super::block::{Block, Site, expression_reference};
use super::{Prepared, measure_not_carried};
use crate::error::{BindCode, BindDiagnostic, BindError};
use crate::names::{written_expression_reference, written_identifier};
use crate::not_found::not_found;
use crate::walk::for_each_node_mut;

/// The exposed name, as written, of the pass-through relation `inner` at `position` of
/// `block`, once `EQRY-16` is ruled out: the relation must be the only relation of `FROM`, and
/// its block must have no `DISTINCT`, no `ORDER BY` and no `LIMIT` (SQN-3.4, SQN-5.4).
pub(super) fn check_carried(
    block: &Block,
    position: usize,
    inner: &Prepared,
) -> Result<String, BindError> {
    let relation = match position {
        0 => &block.relation,
        _ => block
            .joins
            .get(position.saturating_sub(1))
            .map_or(&block.relation, |join| &join.relation),
    };
    let exposed = written_identifier(relation.alias.as_ref().unwrap_or(&relation.dataset));
    if block.relation_count() > 1 {
        return Err(measure_not_carried(
            &format!("the pass-through relation `{exposed}`, joined to another relation,"),
            &relation.origin,
        ));
    }
    if inner.block.distinct {
        return Err(measure_not_carried(
            &format!("the pass-through relation `{exposed}`, whose block has SELECT DISTINCT,"),
            &relation.origin,
        ));
    }
    if inner.block.limit.is_some() || !inner.block.order.is_empty() {
        return Err(measure_not_carried(
            &format!("the pass-through relation `{exposed}`, whose block has ORDER BY or LIMIT,"),
            &relation.origin,
        ));
    }
    Ok(exposed)
}

/// One output column of a pass-through block: the key of its output name, the expression of
/// its item, and whether it is a measure column.
struct Column {
    key: String,
    expression: Expression,
    measure: bool,
}

/// `block`, which reads the pass-through relation `inner` under the exposed name `exposed` as
/// its only relation, with `inner` substituted: its `FROM` clause, its `WHERE` predicate
/// before the block's own, and each reference to a column of it replaced by the item that
/// defines the column (SQN-3.3).
///
/// # Errors
///
/// `E_NAME_NOT_FOUND` for a reference to a column `inner` does not have;
/// `E_METRIC_IN_DIMENSIONS` for a measure column outside `AGG(…)`, except as a bare item of an
/// unaggregated block; `E_FIELD_IN_METRICS` for `AGG(…)` of a value column (SQN-3.2).
pub(super) fn substitute(
    block: &mut Block,
    inner: Prepared,
    exposed: &str,
) -> Result<(), BindError> {
    let columns = inner_columns(&inner);
    let aggregated = !super::hidden::is_unaggregated(block);
    let exposed_key = normalize_unquoted_identifier(exposed);
    let qualifier = block.qualifier.clone();
    block.rewrite(&mut |expression, site, origin| {
        let bare = matches!(expression, Expression::Reference(_));
        let mut failure = None;
        for_each_node_mut(expression, &mut |node| {
            if failure.is_some() {
                return false;
            }
            let replaced = Replacement {
                columns: &columns,
                exposed_key: &exposed_key,
                qualifier: &qualifier,
                carries: site == Site::Dimension && bare && !aggregated,
                origin,
            }
            .replace(node);
            match replaced {
                Ok(replaced) => !replaced,
                Err(error) => {
                    failure = Some(error);
                    false
                }
            }
        });
        failure.map_or(Ok(()), Err)
    })?;
    let Block {
        relation,
        joins,
        mut filters,
        ..
    } = inner.block;
    block.relation = relation;
    block.joins = joins;
    filters.append(&mut block.filters);
    block.filters = filters;
    Ok(())
}

/// The visible output columns of `inner`.
fn inner_columns(inner: &Prepared) -> Vec<Column> {
    inner
        .block
        .columns
        .iter()
        .zip(&inner.measures)
        .filter_map(|(column, measure)| {
            let OutputColumn::Dimension(dimension) = column else {
                return None;
            };
            let expression = match &dimension.kind {
                QueryDimensionKind::Field { reference } => {
                    Expression::Reference(expression_reference(reference)?)
                }
                QueryDimensionKind::Expression(expression) => expression.clone(),
            };
            Some(Column {
                key: normalize_unquoted_identifier(dimension.output_name.as_str()),
                expression,
                measure: *measure,
            })
        })
        .collect()
}

/// How the references of one expression to the pass-through relation are replaced.
struct Replacement<'replacement> {
    columns: &'replacement [Column],
    exposed_key: &'replacement str,
    /// The qualifier of the references that stand for scalar subqueries.
    qualifier: &'replacement str,
    /// Whether a measure column may stand here: a bare item of an unaggregated block.
    carries: bool,
    origin: &'replacement QueryLocation,
}

impl Replacement<'_> {
    /// `node` with its reference to a column of the relation replaced; whether it was.
    fn replace(&self, node: &mut Expression) -> Result<bool, BindError> {
        match node {
            Expression::Reference(reference) if self.reads(reference) => {
                let column = self.column(reference)?;
                if column.measure && !self.carries {
                    return Err(BindDiagnostic::new(
                        BindCode::MetricInDimensions,
                        format!(
                            "`{}` is a measure column, which is read only through AGG(…)",
                            written_expression_reference(reference)
                        ),
                        self.origin,
                    )
                    .into());
                }
                *node = column.expression.clone();
                Ok(true)
            }
            Expression::MetricAggregate(reference) if self.reads(reference) => {
                let column = self.column(reference)?;
                match (&column.expression, column.measure) {
                    (Expression::Reference(metric), true) => {
                        *reference = metric.clone();
                        Ok(true)
                    }
                    _ => Err(BindDiagnostic::new(
                        BindCode::FieldInMetrics,
                        format!(
                            "`{}` is a value column, which AGG(…) cannot aggregate",
                            written_expression_reference(reference)
                        ),
                        self.origin,
                    )
                    .into()),
                }
            }
            _ => Ok(false),
        }
    }

    /// Whether `reference` reads the relation: unqualified, or qualified by its exposed name.
    fn reads(&self, reference: &Reference) -> bool {
        match &reference.qualifier {
            None => true,
            Some(qualifier) => {
                !(qualifier.is_delimited() && qualifier.text() == self.qualifier)
                    && key(qualifier) == self.exposed_key
            }
        }
    }

    /// The column `reference` names.
    fn column(&self, reference: &Reference) -> Result<&Column, BindError> {
        let wanted = key(&reference.name);
        self.columns
            .iter()
            .find(|column| column.key == wanted)
            .ok_or_else(|| {
                not_found(
                    &written_expression_reference(reference),
                    "field or metric",
                    self.origin,
                    Vec::new(),
                )
            })
    }
}

/// The key an identifier compares on: its text when delimited, else its upper-case mapping
/// (E0D-1.1).
pub(super) fn key(identifier: &Identifier) -> String {
    if identifier.is_delimited() {
        identifier.text().to_owned()
    } else {
        normalize_unquoted_identifier(identifier.text())
    }
}
