//! The joined rows every branch of a query with a join reads (SQJ-5.1 steps 1 to 3): the
//! visible rows of each relation of `FROM`, one `RelationJoin` per join in join order over the
//! join tree (SQJ-5.10), the `WHERE` filter, and the expression dimensions.

use std::collections::BTreeMap;

use menura_model::expression::Expression;
use menura_model::internal_model::{Dataset, NormalizedName};
use menura_representations::bound_query::{BoundJoins, BoundQuery};
use menura_representations::logical_plan::{
    AggregateComponent, NamedExpression, Operation, OutputSchema, PlanNode,
};
use menura_representations::origin::Origin;
use menura_representations::paths::Branches;

use super::names::RelationColumns;
use super::relation_dataset;
use crate::columns::{column_reference, dimension_column, read_fields};
use crate::dimensions::{ComputedDimensions, at};
use crate::error::{InvariantViolation, PlanError};
use crate::followed::PolicyGraph;
use crate::nodes::{component_expression, compute_dimensions, filter};
use crate::policy_visits::RowFilters;
use crate::query_rows::RowSources;
use crate::scan::{instance_scan, scan, with_identity};
use crate::visibility::Visibility;

/// What the joined rows are built from.
pub(super) struct JoinedRows<'input> {
    pub(super) query: &'input BoundQuery,
    pub(super) joins: &'input BoundJoins,
    pub(super) branches: &'input Branches,
    pub(super) columns: &'input RelationColumns,
    pub(super) sources: &'input RowSources<'input>,
    pub(super) filters: &'input RowFilters,
}

/// The rows every branch reads, and the `Aggregate` keys over them.
pub(super) struct SharedRows {
    /// The joined, filtered rows, with the expression dimensions computed.
    pub(super) node: PlanNode,
    /// The key of every dimension, in output order.
    pub(super) keys: Vec<NamedExpression>,
}

/// The expressions the shared rows evaluate, whose columns they read.
struct SharedExpressions<'expressions> {
    keys: &'expressions [NamedExpression],
    computed: Option<&'expressions ComputedDimensions>,
    components: &'expressions [Vec<AggregateComponent>],
    fields: &'expressions [NormalizedName],
    predicate: Option<&'expressions Expression>,
    conditions: &'expressions [Option<Expression>],
}

impl SharedExpressions<'_> {
    /// The fields the expressions read: those of the keys, but not an expression dimension
    /// computed over the rows, then those the computed dimensions, the components, the `WHERE`
    /// filter and the `ON` conditions read.
    fn reads(&self) -> Vec<NormalizedName> {
        let mut read = Vec::new();
        for key in self.keys {
            read_fields(&key.expression, &mut read);
        }
        if let Some(computed) = self.computed {
            read.retain(|name| {
                !computed
                    .expressions
                    .iter()
                    .any(|dimension| dimension.name.as_str() == name.as_str())
            });
            for dimension in &computed.expressions {
                read_fields(&dimension.expression, &mut read);
            }
        }
        for component in self.components.iter().flatten() {
            read_fields(&component_expression(component), &mut read);
        }
        read.extend(self.fields.iter().cloned());
        if let Some(expression) = self.predicate {
            read_fields(expression, &mut read);
        }
        for condition in self.conditions.iter().flatten() {
            read_fields(condition, &mut read);
        }
        read
    }
}

impl JoinedRows<'_> {
    /// The shared rows, which read every column the keys, `components`, the plan columns
    /// `fields`, the `WHERE` filter, the `ON` conditions and the row policies need.
    pub(super) fn shared(
        &self,
        components: &[Vec<AggregateComponent>],
        fields: &[NormalizedName],
    ) -> Result<SharedRows, PlanError> {
        let (keys, computed) = self.keys()?;
        let predicate = self.predicate()?;
        let conditions = self.conditions()?;
        let graph = PolicyGraph::new(self.sources.model, self.sources.index.policies());
        let visibility = Visibility {
            model: self.sources.model,
            graph: &graph,
            filters: self.filters,
            catalog: self.sources.catalog,
            shared: self.sources.shared,
        };
        let expressions = SharedExpressions {
            keys: &keys,
            computed: computed.as_ref(),
            components,
            fields,
            predicate: predicate.as_ref().map(|(expression, _)| expression),
            conditions: &conditions,
        };
        let mut read = expressions.reads();
        read.extend(self.policy_reads(&visibility)?);
        let mut node = self.joined(conditions, &read, &visibility)?;
        if let Some((predicate, origin)) = predicate {
            node = filter(node, predicate, origin);
        }
        if let Some(computed) = &computed {
            node = compute_dimensions(node, computed)?;
        }
        Ok(SharedRows { node, keys })
    }

    /// The visible rows of every relation, combined by one `RelationJoin` per join in join
    /// order: each joins the rows of its left input with those of its right input, a relation
    /// or the result of the joins inside its parentheses (SQJ-5.1 step 2, SQJ-5.10).
    fn joined(
        &self,
        mut conditions: Vec<Option<Expression>>,
        read: &[NormalizedName],
        visibility: &Visibility<'_>,
    ) -> Result<PlanNode, PlanError> {
        let missing = || {
            PlanError::invariant(
                InvariantViolation::UnknownDataset,
                &crate::slice::query_root(),
            )
        };
        let mut inputs: BTreeMap<usize, PlanNode> = BTreeMap::new();
        for position in 0..self.joins.relations.len() {
            inputs.insert(position, self.relation_rows(position, read, visibility)?);
        }
        for index in self.joins.order() {
            let sides = &self.joins.joins.get(index).ok_or_else(missing)?.sides;
            let left = inputs.remove(&sides.left.start).ok_or_else(missing)?;
            let right = inputs.remove(&sides.right.start).ok_or_else(missing)?;
            let condition = conditions.get_mut(index).and_then(Option::take);
            let joined = self.relation_join(left, right, index, condition)?;
            inputs.insert(sides.left.start, joined);
        }
        inputs.remove(&0).ok_or_else(missing)
    }

    /// The keys of the dimensions, in output order: a field dimension reads its column, and an
    /// expression dimension the column that computes it, `menura.dimension_<n>`.
    fn keys(&self) -> Result<(Vec<NamedExpression>, Option<ComputedDimensions>), PlanError> {
        let mut keys = Vec::new();
        let mut computed: Option<ComputedDimensions> = None;
        let bound = self.query.columns().dimensions();
        for (position, (dimension, joined)) in bound.zip(&self.joins.dimensions).enumerate() {
            let fail = |violation| at(violation, &dimension.origin);
            let expression = self
                .columns
                .over_columns(&joined.expression, self.joins)
                .map_err(fail)?;
            let expression = if matches!(joined.expression, Expression::Reference(_)) {
                expression
            } else {
                let name = menura_representations::names::ColumnName::new(&format!(
                    "menura.dimension_{}",
                    position.saturating_add(1)
                ));
                let reference = column_reference(name.as_str()).map_err(fail)?;
                computed
                    .get_or_insert_with(|| ComputedDimensions {
                        expressions: Vec::new(),
                        origin: dimension.origin.clone(),
                    })
                    .expressions
                    .push(NamedExpression {
                        name,
                        expression,
                        derived: None,
                    });
                reference
            };
            keys.push(NamedExpression {
                name: dimension_column(position),
                expression,
                derived: None,
            });
        }
        Ok((keys, computed))
    }

    /// The `WHERE` condition over the plan columns, with its origin, the query, so that its
    /// literals are bound parameters (E6-4.11).
    fn predicate(&self) -> Result<Option<(Expression, Origin)>, PlanError> {
        let (Some(condition), Some(written)) = (&self.joins.filter, self.query.filters().first())
        else {
            return Ok(None);
        };
        let expression = self
            .columns
            .over_columns(condition, self.joins)
            .map_err(|violation| at(violation, &written.origin))?;
        Ok(Some((expression, Origin::Query(written.origin.clone()))))
    }

    /// The `ON` condition of each join, in text order, over the plan columns.
    fn conditions(&self) -> Result<Vec<Option<Expression>>, PlanError> {
        self.joins
            .joins
            .iter()
            .map(|join| {
                join.condition
                    .as_ref()
                    .map(|condition| self.columns.over_columns(condition, self.joins))
                    .transpose()
                    .map_err(|violation| at(violation, &join.origin))
            })
            .collect()
    }

    /// The columns the visible rows of every relation read over its own `Scan`.
    fn policy_reads(&self, visibility: &Visibility<'_>) -> Result<Vec<NormalizedName>, PlanError> {
        let mut read = Vec::new();
        for position in 0..self.joins.relations.len() {
            let dataset = relation_dataset(self.joins, position, self.sources.model)?;
            match self.columns.prefix(position) {
                Some(prefix) => read.extend(visibility.instance_fields(dataset, prefix)?),
                None => read.extend(visibility.fields(dataset)?),
            }
        }
        Ok(read)
    }

    /// The visible rows of the relation at `position`, whose `Scan` reads its columns of
    /// `read` and, for a measured instance, its row identity (E4-6.5c, SQJ-5.7).
    fn relation_rows(
        &self,
        position: usize,
        read: &[NormalizedName],
        visibility: &Visibility<'_>,
    ) -> Result<PlanNode, PlanError> {
        let dataset: &Dataset = relation_dataset(self.joins, position, self.sources.model)?;
        let reads = self.columns.reads_of(read, position);
        let measured = self.joins.measured().contains(&position);
        let identity = self.columns.identity(position).filter(|_| measured);
        let catalog = self.sources.catalog;
        let scanned = match self.columns.prefix(position) {
            None => scan(dataset, &reads, catalog, identity)?,
            Some(prefix) => {
                let scanned = instance_scan(dataset, prefix, &reads, catalog)?;
                match identity {
                    Some(identity) => with_identity(scanned, identity)?,
                    None => scanned,
                }
            }
        };
        visibility.visible_rows(scanned, dataset, self.columns.prefix(position))
    }

    /// The `RelationJoin` of the join at `index` of `left`, the rows of its left input, with
    /// `right`, the rows of its right input, on `condition` (SQJ-5.1 step 2, SQJ-5.3,
    /// SQJ-5.10). A column of a side the join pads is nullable (SQJ-4.6, SQJ-4.9).
    fn relation_join(
        &self,
        left: PlanNode,
        right: PlanNode,
        index: usize,
        condition: Option<Expression>,
    ) -> Result<PlanNode, PlanError> {
        let join = self.joins.joins.get(index).ok_or_else(|| {
            PlanError::invariant(
                InvariantViolation::UnknownDataset,
                &crate::slice::query_root(),
            )
        })?;
        let relation = index.saturating_add(1);
        let prefix = self
            .columns
            .prefix(relation)
            .cloned()
            .ok_or_else(|| at(InvariantViolation::UnknownDataset, &join.origin))?;
        let mut columns = Vec::new();
        for column in left.schema().columns() {
            let mut column = column.clone();
            column.nullable |= join.kind.pads_earlier();
            columns.push(column);
        }
        for column in right.schema().columns() {
            let mut column = column.clone();
            column.nullable |= join.kind.pads_joined();
            columns.push(column);
        }
        let relationships = self
            .branches
            .joins()
            .get(index)
            .map(|followed| followed.relationships.clone())
            .unwrap_or_default();
        PlanNode::new(
            Operation::RelationJoin {
                left: Box::new(left),
                right: Box::new(right),
                relation,
                kind: join.kind,
                condition,
                relationships,
                right_prefix: prefix,
            },
            OutputSchema::new(columns),
            Origin::Query(join.origin.clone()),
        )
        .map_err(PlanError::from)
    }
}
