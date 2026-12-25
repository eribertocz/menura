//! SUM-3.2 and SUM-3.2a: the branches and summaries that never use summaries.

use menura_contracts::normalize_unquoted_identifier;
use menura_contracts::types::catalog::CatalogSchemaDocument;
use menura_contracts::types::common::LogicalType;
use menura_expressions::typing::{Aggregates, Stop, Typed, TypingScope, type_expression};
use menura_model::expression::{AggregateCall, Expression, Reference};
use menura_model::internal_model::{
    Dataset, Field, InternalModel, NormalizedName, Summary, ValueType,
};
use menura_representations::logical_plan::{AggregateComponent, Operation, OutputSchema, PlanNode};

use menura_representations::bound_query::BoundQuery;

use super::branch::BranchShape;
use super::expression_map::{any_node, field_name, references};
use super::restricted::reads_restricted_metric;

/// Whether the branch is excluded by SUM-3.2: it still has a `Deduplicate`, one of its
/// components is read by a metric of the query declared non-additive or semi-additive,
/// it has a `Join` or a propagation `SemiJoin` along a temporal relationship anywhere in its
/// plan (VAL-2.19), or one of its components aggregates a float.
pub(super) fn excluded(shape: &BranchShape<'_>, model: &InternalModel, query: &BoundQuery) -> bool {
    shape.deduplicate
        || reads_restricted_metric(shape, model, query)
        || joins_temporally(shape.aggregate)
        || shape
            .components
            .iter()
            .any(|component| aggregates_float(component, shape.scan.schema()))
}

/// Whether `node` or a node under it is a `Join` or a `SemiJoin` along a temporal
/// relationship: a summary row has no single `from_time` value (VAL-2.19).
fn joins_temporally(node: &PlanNode) -> bool {
    node.any_node(|found| match found.operation() {
        Operation::Join { temporal, .. } => temporal.is_some(),
        Operation::SemiJoin(semi_join) => semi_join.temporal().is_some(),
        _ => false,
    })
}

/// Whether the argument of `component` may be a float: a recomposed float sum can differ
/// from the base (SUM-3.2). The argument is typed by E0F-5a over the columns of the home
/// `Scan`; an argument with no known type is excluded too.
fn aggregates_float(component: &AggregateComponent, schema: &OutputSchema) -> bool {
    let argument = match &component.call {
        AggregateCall::Simple { argument, .. } | AggregateCall::Distinct { argument, .. } => {
            argument.as_ref()
        }
        AggregateCall::CountRows | AggregateCall::Percentile { .. } => return false,
    };
    let resolve = |reference: &Reference| {
        schema
            .columns()
            .iter()
            .find(|column| {
                reference.qualifier.is_none() && column.name.as_str() == reference.name.text()
            })
            .map(|column| Typed::value(column.logical_type.clone(), column.nullable))
            .ok_or(Stop::ReportedElsewhere)
    };
    let scope = TypingScope::new(&resolve, Aggregates::Allowed);
    type_expression(argument, &scope)
        .ok()
        .and_then(|typed| typed.logical().cloned())
        .is_none_or(|logical_type| is_float(&logical_type))
}

fn is_float(logical_type: &LogicalType) -> bool {
    matches!(logical_type, LogicalType::Float { .. })
}

/// Whether a summary row depends on the time or time zone of its build (SUM-3.2a): a
/// dimension `base` field or a field a `base_aggregate` reads uses `CURRENT_*`, directly or
/// through other fields, or reads a `timestamp` with time zone other than as the plain column
/// of a time dimension.
pub(super) fn depends_on_build_time(
    summary: &Summary,
    base: &Dataset,
    catalog: &CatalogSchemaDocument,
) -> bool {
    let reader = FieldReader { base, catalog };
    let dimensions = summary.dimensions.iter().any(|dimension| {
        base.field(&dimension.base).is_none_or(|field| {
            let plain_time = dimension.grain.is_some() && reader.is_plain_column(field);
            reader.reads_now(field, &mut Vec::new())
                || (!plain_time && reader.reads_zoned(field, &mut Vec::new()))
        })
    });
    let measures = summary.measures.iter().any(|measure| {
        let Some(tree) = &measure.base_aggregate else {
            return false;
        };
        reads_now(tree)
            || references(tree).iter().any(|reference| {
                base.field(&NormalizedName::new(&field_name(&reference.name)))
                    .is_none_or(|field| {
                        reader.reads_now(field, &mut Vec::new())
                            || reader.reads_zoned(field, &mut Vec::new())
                    })
            })
    });
    dimensions || measures
}

/// Whether `expression` uses `CURRENT_DATE`, `CURRENT_TIME` or `CURRENT_TIMESTAMP`.
fn reads_now(expression: &Expression) -> bool {
    any_node(expression, &mut |node| {
        matches!(
            node,
            Expression::CurrentDate | Expression::CurrentTime | Expression::CurrentTimestamp
        )
    })
}

fn is_zoned(logical_type: &LogicalType) -> bool {
    matches!(
        logical_type,
        LogicalType::Timestamp {
            with_time_zone: true,
            ..
        }
    )
}

/// Reads the fields of the base dataset and the catalog columns of its relation.
struct FieldReader<'input> {
    base: &'input Dataset,
    catalog: &'input CatalogSchemaDocument,
}

impl FieldReader<'_> {
    /// The other field of the base that `reference` in the expression of `field` names.
    fn other_field(&self, field: &Field, reference: &Reference) -> Option<&Field> {
        let name = NormalizedName::new(&field_name(&reference.name));
        self.base
            .field(&name)
            .filter(|other| other.name != field.name)
    }

    /// Whether `field` is a plain catalog column: its expression is one reference to a column
    /// of the relation.
    fn is_plain_column(&self, field: &Field) -> bool {
        matches!(&field.expression, Some(Expression::Reference(reference))
            if self.other_field(field, reference).is_none())
    }

    fn reads_now(&self, field: &Field, visited: &mut Vec<NormalizedName>) -> bool {
        if visited.contains(&field.name) {
            return false;
        }
        visited.push(field.name.clone());
        let Some(expression) = &field.expression else {
            return false;
        };
        reads_now(expression)
            || references(expression).iter().any(|reference| {
                self.other_field(field, reference)
                    .is_some_and(|other| self.reads_now(other, visited))
            })
    }

    fn reads_zoned(&self, field: &Field, visited: &mut Vec<NormalizedName>) -> bool {
        if visited.contains(&field.name) {
            return false;
        }
        visited.push(field.name.clone());
        let own = field.typed.as_ref().is_some_and(|typed| {
            matches!(&typed.value_type, ValueType::Logical(logical_type) if is_zoned(logical_type))
        });
        let Some(expression) = &field.expression else {
            return own;
        };
        own || references(expression).iter().any(|reference| {
            match self.other_field(field, reference) {
                Some(other) => self.reads_zoned(other, visited),
                None => self.is_zoned_column(reference),
            }
        })
    }

    /// Whether the catalog column `reference` names in the relation of the base is a
    /// `timestamp` with time zone. E0 stores the reference as the delimited identifier of its
    /// normalized text, so the column is the one whose normalized name equals it (CAT-8.2).
    fn is_zoned_column(&self, reference: &Reference) -> bool {
        self.catalog
            .relations
            .iter()
            .filter(|relation| relation.source == self.base.source)
            .flat_map(|relation| relation.columns.iter())
            .any(|column| {
                normalize_unquoted_identifier(&column.name)
                    == normalize_unquoted_identifier(reference.name.text())
                    && is_zoned(&column.logical_type)
            })
    }
}

#[cfg(test)]
mod tests {
    use menura_contracts::types::common::LogicalType;
    use menura_model::internal_model::{NormalizedName, SourceLocation, ValidToBound};
    use menura_representations::check_shapes::VersionRange;
    use menura_representations::logical_plan::{
        JoinCondition, JoinKind, Operation, OutputSchema, PlanNode, SemiJoinOperation,
        TemporalCoverage,
    };
    use menura_representations::names::{ColumnName, ColumnPrefix};
    use menura_representations::non_empty::NonEmpty;
    use menura_representations::origin::Origin;

    use super::joins_temporally;

    fn node(operation: Operation) -> PlanNode {
        PlanNode::new(
            operation,
            OutputSchema::new(Vec::new()),
            Origin::Model(SourceLocation {
                pointer: "/semantic_model/0".to_owned(),
                line: 1,
                column: 1,
            }),
        )
        .expect("a valid plan node")
    }

    fn scan(dataset: &str) -> PlanNode {
        node(Operation::Scan {
            dataset: NormalizedName::new(dataset),
            row_identity: None,
        })
    }

    fn coverage() -> TemporalCoverage {
        TemporalCoverage {
            from_time: ColumnName::new("SOLD_ON"),
            range: VersionRange {
                valid_from: ColumnName::new("VALID_FROM"),
                valid_to: ColumnName::new("VALID_TO"),
                valid_to_bound: ValidToBound::Exclusive,
                open_end: None,
            },
            compared_as: LogicalType::Date,
        }
    }

    /// A `Join` of `SALES` with the visible rows of `CUSTOMERS`, which propagate a policy
    /// along `REGIONS`, temporal when `temporal` is set.
    fn branch(temporal: bool) -> PlanNode {
        let keys = NonEmpty::one(JoinCondition {
            left: ColumnName::new("REGION_ID"),
            right: ColumnName::new("REGION_ID"),
        });
        let visible = node(Operation::SemiJoin(SemiJoinOperation::new(
            scan("CUSTOMERS"),
            NormalizedName::new("CUSTOMER_REGION"),
            keys.clone(),
            temporal.then(coverage),
            scan("REGIONS"),
            std::sync::Arc::new(scan("REGIONS")),
        )));
        node(Operation::Join {
            left: Box::new(scan("SALES")),
            right: Box::new(visible),
            relationship: NormalizedName::new("SALE_CUSTOMER"),
            kind: JoinKind::Left,
            on: keys,
            temporal: None,
            right_prefix: ColumnPrefix::new("SALE_CUSTOMER."),
        })
    }

    #[test]
    fn val_2_19_a_temporal_semi_join_anywhere_in_the_join_tree_excludes_the_branch() {
        assert!(joins_temporally(&branch(true)));
        assert!(!joins_temporally(&branch(false)));
    }
}
