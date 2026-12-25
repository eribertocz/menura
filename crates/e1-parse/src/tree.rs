//! The query tree of the wide-table form (E1-5), each element with its origin.

use menura_contracts::types::common::ResultBinding;
use menura_contracts::types::query::{
    CompilerExtension, DateRange, DimensionItem, MetricItem, OrderItem, PathChoice, TimeGrain,
    WideTableQuery,
};
use menura_representations::names::OutputName;
use menura_representations::origin::QueryLocation;
use menura_representations::query_tree::{
    QueryDateRange, QueryDimension, QueryDimensionKind, QueryFilter, QueryLimit, QueryMetric,
    QueryMetricKind, QueryOrderItem, QueryPath, QueryReference, QueryTree, QueryTreeParts,
    TimeGrainChoice,
};
use menura_representations::time::QueryTime;

use crate::error::{ParseError, ParseErrorCode};
use crate::grouping_extension::{grouping_output, grouping_sets};
use crate::pointer::{self, DIMENSIONS, METRICS};
use crate::rankings::rankings;
use crate::references::split_reference;

/// Builds the tree of a wide-table query whose filters are already parsed, under the result
/// binding `binding`, with the alias as written of each output column (QRY-8.3). Dimensions
/// come before metrics, the grouping output of `grouping_sets` follows the metrics (SQG-9.3),
/// and the rank outputs of `rankings` follow them (E1-5 "Column order", RNK-3.5).
pub(crate) fn wide_table_tree(
    query: &WideTableQuery,
    time: QueryTime,
    filters: Vec<QueryFilter>,
    binding: ResultBinding,
) -> Result<QueryTree, ParseError> {
    let extension = query.nonportable_extensions.iter().flatten().next();
    let dimensions: Vec<QueryDimension> = query
        .dimensions
        .iter()
        .flatten()
        .enumerate()
        .map(|(index, item)| dimension(index, item))
        .collect::<Result<_, _>>()?;
    let mut metrics: Vec<QueryMetric> = query
        .metrics
        .iter()
        .flatten()
        .enumerate()
        .map(|(index, item)| metric(index, item))
        .collect::<Result<_, _>>()?;
    if let Some(extension) = extension.and_then(|entry| entry.data.grouping_sets.as_ref()) {
        let output = grouping_output(extension, dimensions.len()).ok_or_else(|| {
            broken_invariant(
                &pointer::extension_member(0, "grouping_sets"),
                "a placeholder is a delimited name",
            )
        })?;
        metrics.push(output);
    }
    let mut parts = match extension {
        Some(extension) => extension_parts(&extension.data)?,
        None => QueryTreeParts::default(),
    };
    parts.filters = filters;
    let aliases = column_aliases(query);
    Ok(QueryTree::wide_table(dimensions, metrics, time, parts)
        .with_result_binding(binding, aliases))
}

/// The alias as written of each dimension, then of each metric, in output order; `None` for
/// an entry without one.
fn column_aliases(query: &WideTableQuery) -> Vec<Option<OutputName>> {
    let dimensions = query.dimensions.iter().flatten().map(|item| match item {
        DimensionItem::Reference(_) => None,
        DimensionItem::Aliased(aliased) => aliased.alias.as_deref(),
    });
    let metrics = query.metrics.iter().flatten().map(|item| match item {
        MetricItem::Reference(_) => None,
        MetricItem::Aliased(aliased) => aliased.alias.as_deref(),
    });
    dimensions
        .chain(metrics)
        .map(|alias| alias.map(OutputName::new))
        .collect()
}

fn dimension(index: usize, item: &DimensionItem) -> Result<QueryDimension, ParseError> {
    let (field, alias) = match item {
        DimensionItem::Reference(field) => (field, None),
        DimensionItem::Aliased(aliased) => (&aliased.field, aliased.alias.as_deref()),
    };
    let origin = pointer::item(DIMENSIONS, index);
    let reference = reference(field, &origin)?;
    Ok(QueryDimension {
        output_name: output_name(alias, &reference),
        kind: QueryDimensionKind::Field { reference },
        origin: at(&origin),
    })
}

fn metric(index: usize, item: &MetricItem) -> Result<QueryMetric, ParseError> {
    let (text, alias) = match item {
        MetricItem::Reference(text) => (text, None),
        MetricItem::Aliased(aliased) => (&aliased.metric, aliased.alias.as_deref()),
    };
    let origin = pointer::item(METRICS, index);
    let reference = reference(text, &origin)?;
    Ok(QueryMetric {
        output_name: output_name(alias, &reference),
        kind: QueryMetricKind::Reference(reference),
        origin: at(&origin),
        literal_origins: Vec::new(),
    })
}

/// The alias as written, or else the last part of the reference (E1-5.1).
fn output_name(alias: Option<&str>, reference: &QueryReference) -> OutputName {
    alias.map_or_else(|| OutputName::from_reference(reference), OutputName::new)
}

/// The extension elements other than filters, as written (QRY-4). E2 matches time grains to
/// dimensions (QRY-4.1).
fn extension_parts(data: &CompilerExtension) -> Result<QueryTreeParts, ParseError> {
    let time_grains = data
        .time_grains
        .iter()
        .flatten()
        .enumerate()
        .map(|(index, entry)| time_grain(index, entry))
        .collect::<Result<_, _>>()?;
    let paths = data
        .paths
        .iter()
        .flatten()
        .enumerate()
        .map(|(index, choice)| path(index, choice))
        .collect::<Result<_, _>>()?;
    let order = data
        .order_by
        .iter()
        .flatten()
        .enumerate()
        .map(|(index, item)| order_item(index, item))
        .collect();
    Ok(QueryTreeParts {
        filters: Vec::new(),
        time_grains,
        date_range: data.date_range.as_ref().map(date_range).transpose()?,
        paths,
        order,
        limit: data.limit.map(|rows| QueryLimit {
            rows,
            origin: at(&pointer::extension_member(0, "limit")),
        }),
        rankings: data.rankings.as_deref().map(rankings).unwrap_or_default(),
        joins: Vec::new(),
        nesting: None,
        grouping: None,
        grouping_extension: data.grouping_sets.as_ref().map(grouping_sets),
    })
}

fn time_grain(index: usize, entry: &TimeGrain) -> Result<TimeGrainChoice, ParseError> {
    let origin = pointer::item(&pointer::extension_member(0, "time_grains"), index);
    Ok(TimeGrainChoice {
        dimension: reference(&entry.dimension, &origin)?,
        grain: entry.grain,
        origin: at(&origin),
    })
}

fn date_range(range: &DateRange) -> Result<QueryDateRange, ParseError> {
    let origin = pointer::extension_member(0, "date_range");
    Ok(QueryDateRange {
        dimension: reference(&range.dimension, &origin)?,
        bounds: range.bounds.clone(),
        origin: at(&origin),
    })
}

fn path(index: usize, choice: &PathChoice) -> Result<QueryPath, ParseError> {
    let origin = pointer::item(&pointer::extension_member(0, "paths"), index);
    let relationships = choice
        .relationships
        .iter()
        .map(|text| reference(text, &origin))
        .collect::<Result<_, _>>()?;
    let from = reference(&choice.from, &origin)?;
    let to = reference(&choice.to, &origin)?;
    QueryPath::new(from, to, relationships, at(&origin))
        .ok_or_else(|| broken_invariant(&origin, "a path has at least one relationship"))
}

fn order_item(index: usize, item: &OrderItem) -> QueryOrderItem {
    QueryOrderItem {
        output: OutputName::new(&item.output),
        direction: item.direction,
        nulls: item.nulls,
        origin: at(&pointer::item(
            &pointer::extension_member(0, "order_by"),
            index,
        )),
    }
}

fn reference(text: &str, origin: &str) -> Result<QueryReference, ParseError> {
    split_reference(text).ok_or_else(|| broken_invariant(origin, "a reference has one part"))
}

fn at(pointer: &str) -> QueryLocation {
    QueryLocation::new(pointer, None)
}

/// A document that passed its JSON Schema but breaks a guarantee of that schema.
fn broken_invariant(pointer: &str, guarantee: &str) -> ParseError {
    ParseError::new(
        ParseErrorCode::InvalidQuery,
        pointer,
        format!("the query does not match its schema: {guarantee}"),
    )
}
