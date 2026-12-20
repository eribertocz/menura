//! Row 3 of E2-5 over the joins of a SQL-form query (SQJ-3.5): each joined relation, then the
//! references of its `ON` condition; and the references of any condition, filter or `ON`.

use menura_model::expression::Expression;
use menura_representations::origin::QueryLocation;
use menura_representations::query_tree::{QueryJoin, QueryTree};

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
    pub(crate) targets: Vec<ResolvedName>,
}

/// The joins of `tree`, in text order: each joined relation, then the references of its `ON`
/// condition, read in the relations before it and itself (SQJ-3.5, SQJ-2.5). Each joined
/// relation's scope is added to `scopes`, which holds the first relation's.
pub(super) fn resolve_joins<'tree>(
    tree: &'tree QueryTree,
    scopes: &mut Vec<RelationScope>,
    resolver: &mut Resolver<'_>,
) -> Result<Vec<ResolvedJoin<'tree>>, BindError> {
    let mut joins = Vec::new();
    for join in tree.joins() {
        let joined = resolve_relation(&join.relation, resolver)?;
        scopes.push(joined.scope.clone());
        let targets = match &join.condition {
            Some(condition) => condition_targets(
                &condition.expression,
                NameScope::Relations(scopes),
                &condition.origin,
                resolver,
            )?,
            None => Vec::new(),
        };
        joins.push(ResolvedJoin {
            join,
            scope: joined.scope,
            targets,
        });
    }
    Ok(joins)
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
