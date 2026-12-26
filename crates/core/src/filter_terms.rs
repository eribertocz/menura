//! The filter terms of a compiled plan (PLN-9): the comparisons of the query's filters against
//! values, each with the fields it reads and the plan parameters its value side reads.
//!
//! The terms come from the bound query and from what E6 recorded while it wrote the
//! query-filter predicate: the parameters each side of each comparison reads. The predicate is
//! the query filters, in order, then the `date_range` predicate (E4-4.0d), so its comparisons
//! in pre-order are those of the query in the same order.

use std::collections::BTreeSet;

use menura_contracts::types::common::LogicalType;
use menura_contracts::types::compiled_plan::{FilterOperator, FilterTerm};
use menura_model::expression::{BinaryOperator, Expression, LikeCase};
use menura_model::internal_model::{FieldPath, InternalModel, ValueType};
use menura_representations::bound_query::{BoundDateRange, BoundFilter, BoundQuery};
use menura_representations::origin::QueryLocation;

use crate::lineage::references::{normalized_name, references};

/// What one side of a comparison of the query-filter predicate reads in the plan.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct SideBindings {
    /// The positions of the parameters it reads, in order of first appearance.
    pub(crate) positions: Vec<u64>,
    /// Whether it contains a literal written in the SQL (E6-4.11).
    pub(crate) inlined: bool,
}

/// What each side of one comparison reads, in the order of E6's comparison sides.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct ComparisonBindings {
    /// One entry per side.
    pub(crate) sides: Vec<SideBindings>,
}

/// What the comparisons of one written query-filter predicate read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FilterBindings {
    /// The query element of the `Filter` node.
    pub(crate) origin: QueryLocation,
    /// One entry per comparison of the predicate, in pre-order.
    pub(crate) comparisons: Vec<ComparisonBindings>,
}

/// The filter terms of `query` over `model`, whose plan's query-filter predicates read what
/// `bindings` records (PLN-9). `[]` when the query has no term (PLN-9.5).
pub(crate) fn filter_terms(
    query: &BoundQuery,
    model: &InternalModel,
    bindings: &[FilterBindings],
) -> Vec<FilterTerm> {
    let range_terms = query
        .date_range()
        .map(|range| range_operators(range, model))
        .unwrap_or_default();
    let filter_comparisons: usize = query
        .filters()
        .iter()
        .map(|filter| comparisons(&filter.expression).len())
        .sum();
    let recorded = recorded_comparisons(
        query,
        bindings,
        filter_comparisons,
        filter_comparisons.saturating_add(range_terms.len()),
    );
    let mut next = recorded.iter();
    let mut terms = Vec::new();
    for filter in query.filters() {
        for comparison in comparisons(&filter.expression) {
            let sides = next.next().map(|recorded| recorded.sides.as_slice());
            terms.extend(comparison_term(
                comparison,
                filter,
                sides.unwrap_or_default(),
            ));
        }
    }
    if let Some(range) = query.date_range() {
        for operator in range_terms {
            let sides = next.next().map(|recorded| recorded.sides.as_slice());
            terms.push(range_term(range, operator, sides.unwrap_or_default()));
        }
    }
    terms
}

/// The comparisons of the query-filter predicate, from the first written `Filter` of the query
/// element that holds them all, or, for the comparisons of the filters, one that holds only
/// those, without the `date_range` (E4-7.5). A comparison no such `Filter` writes, as in a
/// branch E5 folds to an empty input (E5-3.6), reads no parameter.
fn recorded_comparisons(
    query: &BoundQuery,
    bindings: &[FilterBindings],
    filter_comparisons: usize,
    all_comparisons: usize,
) -> Vec<ComparisonBindings> {
    let origin = query
        .filters()
        .first()
        .map(|filter| &filter.origin)
        .or_else(|| query.date_range().map(|range| &range.origin));
    let of_query = |count: usize| {
        bindings
            .iter()
            .find(|recorded| {
                Some(&recorded.origin) == origin && recorded.comparisons.len() == count
            })
            .map(|recorded| recorded.comparisons.clone())
    };
    // A query whose every query-filter `Filter` E5 removed, folding each branch to an empty
    // input (E5-3.6), has no recorded predicate: its value sides read no parameter of the
    // plan, so its terms list none rather than failing the compilation.
    of_query(all_comparisons)
        .or_else(|| of_query(filter_comparisons))
        .unwrap_or_default()
}

/// Every comparison of `expression`, in pre-order: each before the comparisons inside it.
fn comparisons(expression: &Expression) -> Vec<&Expression> {
    let mut found = Vec::new();
    let mut pending = vec![expression];
    while let Some(current) = pending.pop() {
        if is_comparison(current) {
            found.push(current);
        }
        pending.extend(current.children_outside_aggregates().into_iter().rev());
    }
    found
}

/// Whether E6 records `expression` as a comparison: the six comparison operators, `IN`,
/// `BETWEEN`, `LIKE` and `ILIKE`, and `IS NULL`, each with its negation.
fn is_comparison(expression: &Expression) -> bool {
    match expression {
        Expression::Binary { operator, .. } => comparison_operator(*operator).is_some(),
        Expression::InList { .. }
        | Expression::Between { .. }
        | Expression::Like { .. }
        | Expression::IsNull { .. } => true,
        _ => false,
    }
}

/// The term of `comparison`, a comparison of `filter` whose sides read `sides`, when it is one
/// (PLN-9.1).
fn comparison_term(
    comparison: &Expression,
    filter: &BoundFilter,
    sides: &[SideBindings],
) -> Option<FilterTerm> {
    match comparison {
        Expression::Binary {
            operator,
            left,
            right,
        } => binary_term(*operator, left, right, filter, sides),
        Expression::IsNull { operand, negated } => {
            let operator = negated_or(*negated, FilterOperator::IsNotNull, FilterOperator::IsNull);
            null_term(operator, operand, filter)
        }
        _ => {
            let (operator, tested, values) = tested_comparison(comparison)?;
            let objects = fields_read(&[tested], filter);
            let is_value_side = values
                .iter()
                .all(|value| fields_read(&[value], filter).is_empty() && !uses_attribute(value));
            (!objects.is_empty() && is_value_side).then(|| term(objects, operator, sides.get(1)))
        }
    }
}

/// The operator, tested expression and values of an `IN`, `BETWEEN` or `LIKE` comparison and
/// their negations; `ILIKE` is not a term (PLN-9.1).
fn tested_comparison(
    comparison: &Expression,
) -> Option<(FilterOperator, &Expression, Vec<&Expression>)> {
    match comparison {
        Expression::InList {
            operand,
            list,
            negated,
        } => Some((
            negated_or(*negated, FilterOperator::NotIn, FilterOperator::In),
            operand,
            list.iter().collect(),
        )),
        Expression::Between {
            operand,
            low,
            high,
            negated,
        } => Some((
            negated_or(
                *negated,
                FilterOperator::NotBetween,
                FilterOperator::Between,
            ),
            operand,
            vec![low.as_ref(), high.as_ref()],
        )),
        Expression::Like {
            operand,
            pattern,
            case: LikeCase::Sensitive,
            negated,
        } => Some((
            negated_or(*negated, FilterOperator::NotLike, FilterOperator::Like),
            operand,
            vec![pattern.as_ref()],
        )),
        _ => None,
    }
}

/// The term of `left operator right`, with the operator mirrored when the value is on the
/// left (PLN-9.3).
fn binary_term(
    operator: BinaryOperator,
    left: &Expression,
    right: &Expression,
    filter: &BoundFilter,
    sides: &[SideBindings],
) -> Option<FilterTerm> {
    let written = comparison_operator(operator)?;
    let left_fields = fields_read(&[left], filter);
    let right_fields = fields_read(&[right], filter);
    match (left_fields.is_empty(), right_fields.is_empty()) {
        (false, true) if !uses_attribute(right) => Some(term(left_fields, written, sides.get(1))),
        (true, false) if !uses_attribute(left) => {
            Some(term(right_fields, mirrored(written), sides.first()))
        }
        _ => None,
    }
}

/// The term of `operand IS [NOT] NULL`, which has no value side (PLN-9.3).
fn null_term(
    operator: FilterOperator,
    operand: &Expression,
    filter: &BoundFilter,
) -> Option<FilterTerm> {
    let objects = fields_read(&[operand], filter);
    (!objects.is_empty()).then(|| term(objects, operator, None))
}

/// The term on `objects` with `operator` whose value side reads `value`.
fn term(
    objects: Vec<String>,
    operator: FilterOperator,
    value: Option<&SideBindings>,
) -> FilterTerm {
    let value = value.cloned().unwrap_or_default();
    FilterTerm::new(objects, operator, value.positions, value.inlined)
}

/// The operators of the `date_range` predicate of QRY-4.2 on `range`'s field: `>=` and `<=`
/// for a `date`; `>=` and `<` for a timestamp, without `<` when the range has no upper bound
/// (PLN-9.4).
fn range_operators(range: &BoundDateRange, model: &InternalModel) -> Vec<FilterOperator> {
    let value_type = model
        .dataset(&range.field.dataset)
        .and_then(|dataset| dataset.field(&range.field.field))
        .and_then(|field| field.typed.as_ref())
        .map(|typed| &typed.value_type);
    let unbounded = (range.to.year(), range.to.month(), range.to.day()) == (9999, 12, 31);
    match value_type {
        Some(ValueType::Logical(LogicalType::Date)) => {
            vec![FilterOperator::GreaterOrEqual, FilterOperator::LessOrEqual]
        }
        Some(ValueType::Logical(LogicalType::Timestamp { .. })) if unbounded => {
            vec![FilterOperator::GreaterOrEqual]
        }
        Some(ValueType::Logical(LogicalType::Timestamp { .. })) => {
            vec![FilterOperator::GreaterOrEqual, FilterOperator::Less]
        }
        _ => Vec::new(),
    }
}

/// The term of one bound of `range`, whose value side is the bound (PLN-9.4).
fn range_term(
    range: &BoundDateRange,
    operator: FilterOperator,
    sides: &[SideBindings],
) -> FilterTerm {
    term(vec![written_field(&range.field)], operator, sides.get(1))
}

/// The fields `expressions` read, written `field:<dataset>.<field>` in CON-5 order without
/// duplicates (PLN-9.2). A reference without qualifier reads the filter's only dataset.
fn fields_read(expressions: &[&Expression], filter: &BoundFilter) -> Vec<String> {
    let mut fields = BTreeSet::new();
    for expression in expressions {
        for reference in references(expression) {
            let dataset = match (&reference.qualifier, filter.datasets.as_slice()) {
                (Some(qualifier), _) => normalized_name(qualifier),
                (None, [only]) => only.clone(),
                (None, _) => continue,
            };
            fields.insert(FieldPath {
                dataset,
                field: normalized_name(&reference.name),
            });
        }
    }
    fields.iter().map(written_field).collect()
}

/// `field` as `model_inputs` writes it: `field:<dataset>.<field>`, normalized (PLN-4.4).
fn written_field(field: &FieldPath) -> String {
    format!("field:{}.{}", field.dataset.as_str(), field.field.as_str())
}

/// Whether `expression` reads `USER_ATTRIBUTE` anywhere.
fn uses_attribute(expression: &Expression) -> bool {
    matches!(expression, Expression::UserAttribute(_))
        || expression
            .children_outside_aggregates()
            .into_iter()
            .any(uses_attribute)
}

/// The term operator of a binary `operator`, when it is one of `=` to `>=` (PLN-9.3).
fn comparison_operator(operator: BinaryOperator) -> Option<FilterOperator> {
    match operator {
        BinaryOperator::Equal => Some(FilterOperator::Equal),
        BinaryOperator::NotEqual => Some(FilterOperator::NotEqual),
        BinaryOperator::Less => Some(FilterOperator::Less),
        BinaryOperator::LessOrEqual => Some(FilterOperator::LessOrEqual),
        BinaryOperator::Greater => Some(FilterOperator::Greater),
        BinaryOperator::GreaterOrEqual => Some(FilterOperator::GreaterOrEqual),
        _ => None,
    }
}

/// The operator of `value operator field` written as `field operator' value` (PLN-9.3).
fn mirrored(operator: FilterOperator) -> FilterOperator {
    match operator {
        FilterOperator::Less => FilterOperator::Greater,
        FilterOperator::LessOrEqual => FilterOperator::GreaterOrEqual,
        FilterOperator::Greater => FilterOperator::Less,
        FilterOperator::GreaterOrEqual => FilterOperator::LessOrEqual,
        other => other,
    }
}

/// `when_negated` for a negated comparison (`NOT IN`, `NOT LIKE`, …), `otherwise` if not.
fn negated_or(
    negated: bool,
    when_negated: FilterOperator,
    otherwise: FilterOperator,
) -> FilterOperator {
    if negated { when_negated } else { otherwise }
}
