//! Row 3 of E2-5 over the joins of a SQL-form query (SQJ-3.5): each joined relation, then the
//! references of the `ON` conditions written after it; and the references of any condition,
//! filter or `ON`.

use menura_model::expression::{Expression, Identifier};
use menura_representations::origin::QueryLocation;
use menura_representations::query_tree::{
    JoinSides, QueryJoin, QueryJoinCondition, QueryTree, join_order,
};

use super::using::{UsingSide, using_condition};
use super::{expected_reference, position, resolve_relation};
use crate::authorized_query::ResolvedName;
use crate::error::BindError;
use crate::not_found::expression_not_found;
use crate::resolver::{NameScope, RelationScope, Resolver};
use crate::walk::nodes;

/// SQL form: a join of `FROM`, its relation and the references of its `ON` condition
/// resolved and authorized, in written order (SQJ-3).
#[derive(Debug, Clone)]
pub(crate) struct ResolvedJoin<'tree> {
    pub(crate) join: &'tree QueryJoin,
    pub(crate) scope: RelationScope,
    /// Its `ON` condition: the one written, or the one its `USING` list means (SQJ-2.9);
    /// `None` for a cross join.
    pub(crate) condition: Option<QueryJoinCondition>,
    pub(crate) targets: Vec<ResolvedName>,
}

/// The joins of `tree`, in the order of [`QueryTree::joins`], resolved in text order: each
/// relation, then the conditions written after it, in join order, each read in the relations
/// of its two inputs (SQJ-3.5, SQJ-2.5, SQJ-2.14). Each joined relation's scope is added to
/// `scopes`, which holds the first relation's.
pub(super) fn resolve_joins<'tree>(
    tree: &'tree QueryTree,
    scopes: &mut Vec<RelationScope>,
    resolver: &mut Resolver<'_>,
) -> Result<Vec<ResolvedJoin<'tree>>, BindError> {
    let joins = tree.joins();
    let sides: Vec<JoinSides> = joins.iter().map(|join| join.sides.clone()).collect();
    let order = join_order(&sides);
    let names: Vec<Identifier> = tree
        .relation()
        .into_iter()
        .chain(joins.iter().map(|join| &join.relation))
        .map(|relation| relation.alias.as_ref().unwrap_or(&relation.dataset).clone())
        .collect();
    let mut results: Vec<ResolvedJoin<'tree>> = Vec::new();
    for join in joins {
        let joined = resolve_relation(&join.relation, resolver)?;
        scopes.push(joined.scope.clone());
        results.push(ResolvedJoin {
            join,
            scope: joined.scope,
            condition: None,
            targets: Vec::new(),
        });
        let written = order.iter().filter(|index| {
            sides
                .get(**index)
                .is_some_and(|side| side.right.end == scopes.len())
        });
        for index in written {
            let (Some(join), Some(slot)) = (joins.get(*index), results.get_mut(*index)) else {
                continue;
            };
            let (condition, targets) = join_condition(join, scopes, &names, resolver)?;
            slot.condition = condition;
            slot.targets = targets;
        }
    }
    Ok(results)
}

/// The `ON` condition of `join`, written or meant by its `USING` list, and the targets of its
/// references, read in the relations of its two inputs among `scopes`, whose exposed names as
/// written are `names`.
fn join_condition(
    join: &QueryJoin,
    scopes: &[RelationScope],
    names: &[Identifier],
    resolver: &mut Resolver<'_>,
) -> Result<(Option<QueryJoinCondition>, Vec<ResolvedName>), BindError> {
    let condition = match (&join.condition, &join.using) {
        (Some(condition), _) => condition.clone(),
        (None, Some(using)) => {
            let side = |range: &std::ops::Range<usize>| UsingSide {
                scopes: scopes.get(range.clone()).unwrap_or_default(),
                names: names.get(range.clone()).unwrap_or_default(),
            };
            using_condition(
                using,
                side(&join.sides.left),
                side(&join.sides.right),
                resolver,
            )?
        }
        (None, None) => return Ok((None, Vec::new())),
    };
    let in_scope = scopes.get(join.sides.scope()).unwrap_or_default();
    let targets = condition_targets(
        &condition.expression,
        NameScope::Relations(in_scope),
        &condition.origin,
        resolver,
    )?;
    Ok((Some(condition), targets))
}

/// The targets of the references of the condition `expression` of a filter or an `ON`
/// condition, written at `origin`, in the order they appear in its text (E2-5.3, SQJ-3.5).
pub(super) fn condition_targets(
    expression: &Expression,
    scope: NameScope<'_>,
    origin: &QueryLocation,
    resolver: &mut Resolver<'_>,
) -> Result<Vec<ResolvedName>, BindError> {
    let mut targets = Vec::new();
    for (reference, expected) in nodes(expression).into_iter().filter_map(expected_reference) {
        let target = resolver
            .scoped_expression_reference(scope, reference, position(expected))
            .ok_or_else(|| expression_not_found(reference, expected, scope, origin, resolver))?;
        targets.push(target);
    }
    Ok(targets)
}
