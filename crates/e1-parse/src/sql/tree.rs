//! The query tree of a checked SQL statement (E1-5): columns in `SELECT` order (E1-4.3).

use menura_model::expression::{Identifier, Reference};
use menura_representations::columns::OutputColumn;
use menura_representations::grouping::GroupingItem;
use menura_representations::names::OutputName;
use menura_representations::origin::QueryLocation;
use menura_representations::query_tree::{
    QueryDimension, QueryDimensionKind, QueryMetric, QueryMetricKind, QueryReference, ReferencePart,
};

use super::grouping::Items;
use super::items::{ItemKind, output_identifier};
use super::position::{Failure, location, unparsable};

/// The output columns of `items`, in `SELECT` order; `calls` holds, for each item, the
/// arguments of each of its `GROUPING (…)` calls as item positions.
///
/// # Errors
///
/// None in practice: a reference always has its name as a part.
pub(super) fn columns(
    sql: &str,
    items: &Items,
    calls: Vec<Vec<Vec<usize>>>,
) -> Result<Vec<OutputColumn<QueryDimension, QueryMetric>>, Failure> {
    items
        .iter()
        .zip(calls)
        .map(|(checked, calls)| {
            let (item, kind) = (&checked.item, &checked.kind);
            let output_name =
                OutputName::new(output_identifier(item, kind).map_or("", Identifier::text));
            let origin = location(sql, item.expression.start);
            let tree = item.expression.tree()?.clone();
            let to_query_reference = |reference: &Reference| {
                query_reference(reference)
                    .ok_or_else(|| unparsable(sql, item.expression.start, "expected a reference"))
            };
            Ok(match kind {
                ItemKind::Field(reference) => OutputColumn::Dimension(QueryDimension {
                    kind: QueryDimensionKind::Field {
                        reference: to_query_reference(reference)?,
                    },
                    output_name,
                    origin,
                }),
                ItemKind::Scalar | ItemKind::Subquery | ItemKind::Constant => {
                    OutputColumn::Dimension(QueryDimension {
                        kind: QueryDimensionKind::Expression(tree),
                        output_name,
                        origin,
                    })
                }
                ItemKind::Metric(reference) => metric(
                    QueryMetricKind::Reference(to_query_reference(reference)?),
                    output_name,
                    origin,
                ),
                ItemKind::Grouping => metric(
                    QueryMetricKind::Grouping(GroupingItem::new(tree, calls)),
                    output_name,
                    origin,
                ),
                ItemKind::MetricExpression => OutputColumn::Metric(QueryMetric {
                    kind: QueryMetricKind::Inline(tree),
                    output_name,
                    origin,
                    literal_origins: literal_origins(sql, item),
                }),
            })
        })
        .collect()
}

/// Where each located literal of `item` is written, in written order.
fn literal_origins(sql: &str, item: &super::items::SelectItem) -> Vec<QueryLocation> {
    item.expression
        .literal_offsets
        .iter()
        .map(|offset| location(sql, *offset))
        .collect()
}

/// The metric output of kind `kind`, without located literals.
fn metric(
    kind: QueryMetricKind,
    output_name: OutputName,
    origin: QueryLocation,
) -> OutputColumn<QueryDimension, QueryMetric> {
    OutputColumn::Metric(QueryMetric {
        kind,
        output_name,
        origin,
        literal_origins: Vec::new(),
    })
}

/// The reference `reference` as the parts of a query reference: its qualifier when written,
/// then its name.
fn query_reference(reference: &Reference) -> Option<QueryReference> {
    let first = reference.qualifier.as_ref().map(part);
    QueryReference::new(first.into_iter().chain([part(&reference.name)]).collect())
}

fn part(identifier: &Identifier) -> ReferencePart {
    if identifier.is_delimited() {
        ReferencePart::Delimited(identifier.text().to_owned())
    } else {
        ReferencePart::Regular(identifier.text().to_owned())
    }
}
