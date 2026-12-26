//! A block of a SQL-form query taken apart, so that its relations and expressions can be
//! rewritten, then put back together as a query tree without nesting (SQN-3).

use menura_model::expression::{Expression, Identifier, Reference};
use menura_representations::columns::OutputColumn;
use menura_representations::grouping::GroupingSets;
use menura_representations::origin::QueryLocation;
use menura_representations::query_tree::{
    NestedRelation, QueryDimension, QueryDimensionKind, QueryFilter, QueryJoin, QueryLimit,
    QueryMetric, QueryMetricKind, QueryNesting, QueryOrderItem, QueryReference, QueryRelation,
    QueryTree, QueryTreeParts, ReferencePart, ScalarSubquery,
};
use menura_representations::time::QueryTime;

use crate::error::{BindError, InvariantViolation};

/// Where an expression of a block is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Site {
    /// A `SELECT` item that is a dimension or a value column.
    Dimension,
    /// A `SELECT` item with `AGG(…)`, or a hidden `AGG(…)` term (SQN-4.2, SQN-4.3).
    Metric,
    /// The `WHERE` clause.
    Filter,
    /// An `ON` condition.
    Join,
    /// The `HAVING` clause.
    Having,
    /// The outer side of a correlation of a scalar subquery (SQN-2.6).
    Correlation,
}

/// A block taken apart.
#[derive(Debug, Clone)]
pub(super) struct Block {
    pub(super) relation: QueryRelation,
    pub(super) joins: Vec<QueryJoin>,
    pub(super) columns: Vec<OutputColumn<QueryDimension, QueryMetric>>,
    pub(super) filters: Vec<QueryFilter>,
    pub(super) order: Vec<QueryOrderItem>,
    pub(super) limit: Option<QueryLimit>,
    pub(super) time: QueryTime,
    /// Its `HAVING` condition (SQN-4.3).
    pub(super) having: Option<QueryFilter>,
    /// The `AGG(…)` terms of `ORDER BY` that no item returns (SQN-4.2).
    pub(super) hidden: Vec<QueryMetric>,
    /// The `ORDER BY` items of an unaggregated block that no item returns (SQN-4.9).
    pub(super) hidden_dimensions: Vec<QueryDimension>,
    /// Its scalar subqueries, numbered from 1 in text order (SQN-2.5).
    pub(super) subqueries: Vec<ScalarSubquery>,
    /// The qualifier of the references that stand for its scalar subqueries.
    pub(super) qualifier: String,
    /// The nested relation each relation of `FROM` names, in `FROM` order.
    pub(super) slots: Vec<Option<NestedRelation>>,
    /// Whether the block is unaggregated (SQN-1.3).
    pub(super) unaggregated: bool,
    /// Whether the block is `SELECT DISTINCT` (SQN-5.4).
    pub(super) distinct: bool,
    /// Its grouping sets (SQG-2), over the output positions of its columns.
    pub(super) grouping: Option<GroupingSets>,
}

impl Block {
    /// The block of `tree`, a SQL-form query.
    pub(super) fn of(tree: &QueryTree) -> Result<Self, BindError> {
        let relation = tree.relation().cloned().ok_or_else(|| {
            BindError::invariant(InvariantViolation::SqlFormElement, &query_origin())
        })?;
        let nesting = tree.nesting();
        Ok(Self {
            relation,
            joins: tree.joins().to_vec(),
            columns: tree.columns().iter().cloned().collect(),
            filters: tree.filters().to_vec(),
            order: tree.order().to_vec(),
            limit: tree.limit().cloned(),
            time: tree.time().clone(),
            having: nesting.and_then(|nesting| nesting.having.clone()),
            hidden: nesting.map_or_else(Vec::new, |nesting| nesting.hidden_metrics.clone()),
            hidden_dimensions: nesting
                .map_or_else(Vec::new, |nesting| nesting.hidden_dimensions.clone()),
            subqueries: nesting.map_or_else(Vec::new, |nesting| nesting.subqueries.clone()),
            qualifier: nesting
                .map_or_else(String::new, |nesting| nesting.subquery_qualifier.clone()),
            slots: nesting.map_or_else(Vec::new, |nesting| nesting.relations.clone()),
            unaggregated: nesting.is_some_and(|nesting| nesting.unaggregated),
            distinct: nesting.is_some_and(|nesting| nesting.distinct),
            grouping: tree.grouping().cloned(),
        })
    }

    /// The query tree of the block, without nesting: its hidden terms and `HAVING` must have
    /// been made columns first.
    pub(super) fn into_tree(self) -> QueryTree {
        let nesting = self.unaggregated.then(|| {
            Box::new(QueryNesting {
                ctes: Vec::new(),
                relations: Vec::new(),
                subqueries: Vec::new(),
                subquery_qualifier: self.qualifier.clone(),
                having: None,
                hidden_metrics: Vec::new(),
                hidden_dimensions: Vec::new(),
                unaggregated: true,
                distinct: false,
                windows: Vec::new(),
            })
        });
        let parts = QueryTreeParts {
            filters: self.filters,
            order: self.order,
            limit: self.limit,
            joins: self.joins,
            nesting,
            grouping: self.grouping,
            ..QueryTreeParts::default()
        };
        QueryTree::in_select_order(self.relation, self.columns, self.time, parts)
    }

    /// The relation at `position` in `FROM`, from 0.
    pub(super) fn relation_mut(&mut self, position: usize) -> Option<&mut QueryRelation> {
        match position {
            0 => Some(&mut self.relation),
            _ => self
                .joins
                .get_mut(position.saturating_sub(1))
                .map(|join| &mut join.relation),
        }
    }

    /// The number of relations of `FROM`.
    pub(super) fn relation_count(&self) -> usize {
        self.joins.len().saturating_add(1)
    }

    /// Calls `rewrite` on every expression of the block, in query order (SQN-3.1): the items,
    /// the `ON` conditions, `WHERE`, `HAVING`, the hidden terms, then the outer sides of the
    /// correlations. A field item and an `AGG(…)` item of one metric are given as the
    /// expression they stand for, and put back as such when they still are one.
    pub(super) fn rewrite(
        &mut self,
        rewrite: &mut impl FnMut(&mut Expression, Site, &QueryLocation) -> Result<(), BindError>,
    ) -> Result<(), BindError> {
        for column in &mut self.columns {
            match column {
                OutputColumn::Dimension(dimension) => rewrite_dimension(dimension, rewrite)?,
                OutputColumn::Metric(metric) => rewrite_metric(metric, rewrite)?,
            }
        }
        for join in &mut self.joins {
            if let Some(condition) = &mut join.condition {
                rewrite(&mut condition.expression, Site::Join, &condition.origin)?;
            }
        }
        for filter in &mut self.filters {
            rewrite(&mut filter.expression, Site::Filter, &filter.origin)?;
        }
        if let Some(having) = &mut self.having {
            rewrite(&mut having.expression, Site::Having, &having.origin)?;
        }
        for metric in &mut self.hidden {
            rewrite_metric(metric, rewrite)?;
        }
        for dimension in &mut self.hidden_dimensions {
            rewrite_dimension(dimension, rewrite)?;
        }
        for subquery in &mut self.subqueries {
            for correlation in &mut subquery.correlations {
                let mut outer = Expression::Reference(correlation.outer.clone());
                rewrite(&mut outer, Site::Correlation, &subquery.origin)?;
                if let Expression::Reference(reference) = outer {
                    correlation.outer = reference;
                }
            }
        }
        Ok(())
    }
}

/// The location of the whole SQL text.
pub(super) fn query_origin() -> QueryLocation {
    QueryLocation::new("/sql", None)
}

/// Calls `rewrite` on the expression a dimension item stands for, and puts it back.
fn rewrite_dimension(
    dimension: &mut QueryDimension,
    rewrite: &mut impl FnMut(&mut Expression, Site, &QueryLocation) -> Result<(), BindError>,
) -> Result<(), BindError> {
    let mut expression = match &dimension.kind {
        QueryDimensionKind::Field { reference } => match expression_reference(reference) {
            Some(reference) => Expression::Reference(reference),
            None => return Ok(()),
        },
        QueryDimensionKind::Expression(expression) => expression.clone(),
    };
    rewrite(&mut expression, Site::Dimension, &dimension.origin)?;
    dimension.kind = match &expression {
        Expression::Reference(reference) => match query_reference(reference) {
            Some(reference) => QueryDimensionKind::Field { reference },
            None => QueryDimensionKind::Expression(expression),
        },
        _ => QueryDimensionKind::Expression(expression),
    };
    Ok(())
}

/// Calls `rewrite` on the expression a metric item stands for, and puts it back.
fn rewrite_metric(
    metric: &mut QueryMetric,
    rewrite: &mut impl FnMut(&mut Expression, Site, &QueryLocation) -> Result<(), BindError>,
) -> Result<(), BindError> {
    let mut expression = match &metric.kind {
        QueryMetricKind::Reference(reference) => match expression_reference(reference) {
            Some(reference) => Expression::MetricAggregate(reference),
            None => return Ok(()),
        },
        QueryMetricKind::Inline(expression) => expression.clone(),
        // An expression over `GROUPING (…)` placeholders, which name `GROUP BY` keys by position
        // and no column (SQG-3.2): there is nothing to rewrite.
        QueryMetricKind::Grouping(_) => return Ok(()),
    };
    rewrite(&mut expression, Site::Metric, &metric.origin)?;
    metric.kind = match &expression {
        Expression::MetricAggregate(reference) => match query_reference(reference) {
            Some(reference) => QueryMetricKind::Reference(reference),
            None => QueryMetricKind::Inline(expression),
        },
        _ => QueryMetricKind::Inline(expression),
    };
    Ok(())
}

/// The expression reference a reference of one or two well-formed parts stands for.
pub(super) fn expression_reference(reference: &QueryReference) -> Option<Reference> {
    let identifier = |part: &ReferencePart| match part {
        ReferencePart::Regular(text) => Identifier::regular(text),
        ReferencePart::Delimited(text) => Identifier::delimited(text),
        ReferencePart::Malformed(_) => None,
    };
    match reference.parts() {
        [name] => Some(Reference {
            qualifier: None,
            name: identifier(name)?,
        }),
        [qualifier, name] => Some(Reference {
            qualifier: Some(identifier(qualifier)?),
            name: identifier(name)?,
        }),
        _ => None,
    }
}

/// The reference of the tree that `reference` stands for.
pub(super) fn query_reference(reference: &Reference) -> Option<QueryReference> {
    let part = |identifier: &Identifier| {
        if identifier.is_delimited() {
            ReferencePart::Delimited(identifier.text().to_owned())
        } else {
            ReferencePart::Regular(identifier.text().to_owned())
        }
    };
    let parts = reference
        .qualifier
        .iter()
        .chain(std::iter::once(&reference.name))
        .map(part)
        .collect();
    QueryReference::new(parts)
}
