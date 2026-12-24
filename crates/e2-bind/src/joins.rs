//! SQL form with a join: the relations and joins of the bound query (SQJ-3), with each element
//! written in relation form, so that later stages know which relation each reference reads.

use menura_model::expression::{Expression, Identifier, Reference};
use menura_model::internal_model::NormalizedName;
use menura_representations::bound_query::{
    BoundFilter, BoundJoin, BoundJoins, BoundRelation, JoinedDimension, relation_reference,
};
use menura_representations::query_tree::{
    QueryDimensionKind, QueryMetricKind, QueryReference, QueryRelation, QueryTree,
};

use crate::canonical::canonical;
use crate::elements::{ResolvedElements, ResolvedJoin, ResolvedRelation};
use crate::error::{BindError, InvariantViolation};
use crate::names::identifier_name;
use crate::resolver::{RelationScope, named_relation};
use crate::walk::for_each_reference_mut;

/// The joins of a query with a join after rows 3 to 9: in relation form for later stages, and
/// each `ON` condition with its references written as model elements, which row 12b types as
/// a filter (SQJ-2.5, E2-3.6).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AuthorizedJoins {
    /// The relations and joins in relation form.
    pub(crate) bound: BoundJoins,
    /// The `ON` condition of each join, in the order of the joins, written with model
    /// elements, the one a `USING` list means included; `None` for a cross join.
    pub(crate) conditions: Vec<Option<BoundFilter>>,
}

/// The joins of `tree`, whose names `elements` resolved; `None` for a query without a join.
///
/// # Errors
///
/// [`InvariantViolation::UnboundElement`] when a reference names no relation, which rows 3 to
/// 9 never let through.
pub(crate) fn authorized_joins(
    tree: &QueryTree,
    elements: &ResolvedElements<'_>,
) -> Result<Option<AuthorizedJoins>, BindError> {
    let Some(first) = &elements.relation else {
        return Ok(None);
    };
    if elements.joins.is_empty() {
        return Ok(None);
    }
    let scopes: Vec<RelationScope> = std::iter::once(first.scope.clone())
        .chain(elements.joins.iter().map(|join| join.scope.clone()))
        .collect();
    let mut relations = vec![bound_relation(first)];
    let mut joins = Vec::new();
    let mut conditions = Vec::new();
    for join in &elements.joins {
        relations.push(bound_relation(&ResolvedRelation {
            scope: join.scope.clone(),
            relation: &join.join.relation,
        }));
        let (bound, typed) = bound_join(join, &scopes)?;
        joins.push(bound);
        conditions.push(typed);
    }
    let bound = BoundJoins {
        dimensions: joined_dimensions(tree, &scopes)?,
        filter: match tree.filters().first() {
            Some(filter) => Some(
                relation_form(&filter.expression, &scopes)
                    .ok_or_else(|| unbound(&filter.origin))?,
            ),
            None => None,
        },
        metric_relations: metric_relations(tree, &scopes)?,
        relations,
        joins,
    };
    Ok(Some(AuthorizedJoins { bound, conditions }))
}

/// The join `join` in relation form, and its `ON` condition written with model elements.
fn bound_join(
    join: &ResolvedJoin<'_>,
    scopes: &[RelationScope],
) -> Result<(BoundJoin, Option<BoundFilter>), BindError> {
    let condition = match &join.condition {
        Some(condition) => Some((
            relation_form(&condition.expression, scopes)
                .ok_or_else(|| unbound(&condition.origin))?,
            BoundFilter {
                expression: canonical(&condition.expression, &join.targets)
                    .ok_or_else(|| unbound(&condition.origin))?,
                datasets: Vec::new(),
                origin: condition.origin.clone(),
            },
        )),
        None => None,
    };
    let (relation_condition, typed) = condition.unzip();
    let bound = BoundJoin {
        kind: join.join.kind,
        condition: relation_condition,
        origin: join.join.relation.origin.clone(),
        sides: join.join.sides.clone(),
    };
    Ok((bound, typed))
}

/// The bound relation of `resolved`.
fn bound_relation(resolved: &ResolvedRelation<'_>) -> BoundRelation {
    let relation: &QueryRelation = resolved.relation;
    BoundRelation {
        dataset: resolved.scope.dataset().clone(),
        name: NormalizedName::new(resolved.scope.exposed()),
        written: relation
            .alias
            .as_ref()
            .unwrap_or(&relation.dataset)
            .text()
            .to_owned(),
        origin: relation.origin.clone(),
    }
}

/// The dimensions of `tree` in relation form, in output order.
fn joined_dimensions(
    tree: &QueryTree,
    scopes: &[RelationScope],
) -> Result<Vec<JoinedDimension>, BindError> {
    tree.columns()
        .dimensions()
        .map(|dimension| {
            let expression = match &dimension.kind {
                QueryDimensionKind::Field { reference } => written_reference(reference)
                    .map(Expression::Reference)
                    .and_then(|expression| relation_form(&expression, scopes)),
                QueryDimensionKind::Expression(expression) => relation_form(expression, scopes),
            }
            .ok_or_else(|| unbound(&dimension.origin))?;
            Ok(JoinedDimension {
                relation: first_relation(&expression, scopes),
                expression,
            })
        })
        .collect()
}

/// For each metric of `tree`, in output order, the position of the relation of each of its
/// `AGG(…)` terms, in written order.
fn metric_relations(
    tree: &QueryTree,
    scopes: &[RelationScope],
) -> Result<Vec<Vec<usize>>, BindError> {
    tree.columns()
        .metrics()
        .map(|metric| {
            let expression = match &metric.kind {
                QueryMetricKind::Reference(reference) => {
                    written_reference(reference).map(Expression::MetricAggregate)
                }
                QueryMetricKind::Inline(expression) => Some(expression.clone()),
                // A grouping item reads no relation (SQG-6.3).
                QueryMetricKind::Grouping(_) => return Ok(Vec::new()),
            }
            .ok_or_else(|| unbound(&metric.origin))?;
            let mut relations = Vec::new();
            let mut complete = true;
            let mut visited = expression;
            for_each_reference_mut(&mut visited, &mut |reference| match relation_position(
                reference, scopes,
            ) {
                Some(position) => relations.push(position),
                None => complete = false,
            });
            if complete {
                Ok(relations)
            } else {
                Err(unbound(&metric.origin))
            }
        })
        .collect()
}

/// The reference a two-part column reference of the query tree writes.
fn written_reference(reference: &QueryReference) -> Option<Reference> {
    let [qualifier, name] = reference.parts() else {
        return None;
    };
    Some(Reference {
        qualifier: Some(part_identifier(qualifier)?),
        name: part_identifier(name)?,
    })
}

/// The identifier of one part of a query reference.
fn part_identifier(part: &menura_representations::query_tree::ReferencePart) -> Option<Identifier> {
    use menura_representations::query_tree::ReferencePart;
    match part {
        ReferencePart::Regular(text) => Identifier::regular(text),
        ReferencePart::Delimited(text) => Identifier::delimited(text),
        ReferencePart::Malformed(_) => None,
    }
}

/// The position of the relation the qualifier of `reference` names.
fn relation_position(reference: &Reference, scopes: &[RelationScope]) -> Option<usize> {
    let qualifier = reference.qualifier.as_ref()?;
    let relation = named_relation(scopes, qualifier.text())?;
    scopes
        .iter()
        .position(|scope| std::ptr::eq(scope, relation))
}

/// `expression` in relation form: each reference qualified by the normalized exposed name of
/// the relation it reads and naming its field by normalized name; `None` when a reference
/// names no relation.
fn relation_form(expression: &Expression, scopes: &[RelationScope]) -> Option<Expression> {
    let mut rewritten = expression.clone();
    let mut complete = true;
    for_each_reference_mut(&mut rewritten, &mut |reference| {
        let written = relation_position(reference, scopes)
            .and_then(|position| scopes.get(position))
            .and_then(|scope| {
                relation_reference(
                    &NormalizedName::new(scope.exposed()),
                    &identifier_name(&reference.name),
                )
            });
        match written {
            Some(written) => *reference = written,
            None => complete = false,
        }
    });
    complete.then_some(rewritten)
}

/// The position of the relation of the first reference of `expression`, a relation-form
/// expression; `None` when it reads no field.
fn first_relation(expression: &Expression, scopes: &[RelationScope]) -> Option<usize> {
    let mut found = None;
    let mut visited = expression.clone();
    for_each_reference_mut(&mut visited, &mut |reference| {
        if found.is_none() {
            found = reference.qualifier.as_ref().and_then(|qualifier| {
                scopes
                    .iter()
                    .position(|scope| scope.exposed() == qualifier.text())
            });
        }
    });
    found
}

/// The invariant error of an element whose names rows 3 to 9 left unbound, at `origin`.
fn unbound(origin: &menura_representations::origin::QueryLocation) -> BindError {
    BindError::invariant(InvariantViolation::UnboundElement, origin)
}
