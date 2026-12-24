//! Row 3 of E2-5 for the `USING` list of a join (SQJ-2.9, SQJ-2.15): the `ON` condition it
//! means, `l1.c1 = r1.c1 AND … AND ln.cn = rn.cn`, where li is the one relation of the left input
//! that has a field named ci and ri the one relation of the right input that has it.

use menura_model::expression::{BinaryOperator, Expression, Identifier, Reference};
use menura_representations::query_tree::{QueryJoinCondition, QueryUsing, QueryUsingName};

use crate::alternatives::ExpectedKind;
use crate::error::{BindCode, BindDiagnostic, BindError, InvariantViolation};
use crate::names::identifier_name;
use crate::not_found::expression_not_found;
use crate::resolver::{NameScope, Position, RelationScope, Resolver};

/// One input of a join (SQJ-2.14): the scopes of its relations and, for each, its exposed name
/// as written.
#[derive(Clone, Copy)]
pub(super) struct UsingSide<'scope> {
    pub(super) scopes: &'scope [RelationScope],
    pub(super) names: &'scope [Identifier],
}

/// The `ON` condition that the `USING` list `using`, between the inputs `left` and `right`,
/// means (SQJ-2.9). Names are taken in list order, first to find an ambiguous name, then to
/// find each side's relation (SQJ-2.15).
///
/// # Errors
///
/// `EQRY-05` for a name that two relations of one input have as a field, before any
/// `E_NAME_NOT_FOUND` of the list; `E_NAME_NOT_FOUND` for a name that is neither a field nor
/// a metric of any relation of one input. A name that is only a metric is kept, so that row 4
/// reports it as `E_METRIC_IN_DIMENSIONS` (SQJ-3.3).
pub(super) fn using_condition(
    using: &QueryUsing,
    left: UsingSide<'_>,
    right: UsingSide<'_>,
    resolver: &mut Resolver<'_>,
) -> Result<QueryJoinCondition, BindError> {
    for name in &using.names {
        for side in [left, right] {
            if side_fields(side, name, resolver).len() > 1 {
                return Err(ambiguous(name));
            }
        }
    }
    let mut condition: Option<Expression> = None;
    for name in &using.names {
        let equality = Expression::Binary {
            operator: BinaryOperator::Equal,
            left: Box::new(side_reference(left, name, resolver)?),
            right: Box::new(side_reference(right, name, resolver)?),
        };
        condition = Some(match condition {
            None => equality,
            Some(previous) => Expression::Binary {
                operator: BinaryOperator::And,
                left: Box::new(previous),
                right: Box::new(equality),
            },
        });
    }
    let expression = condition
        .ok_or_else(|| BindError::invariant(InvariantViolation::UnboundElement, &using.origin))?;
    Ok(QueryJoinCondition {
        expression,
        origin: using.origin.clone(),
        literal_origins: Vec::new(),
    })
}

/// The positions in `side` of the relations that have an authorized field named `name`.
fn side_fields(
    side: UsingSide<'_>,
    name: &QueryUsingName,
    resolver: &mut Resolver<'_>,
) -> Vec<usize> {
    let member = identifier_name(&name.name);
    side.scopes
        .iter()
        .enumerate()
        .filter(|(_, scope)| resolver.has_field(scope, &member))
        .map(|(position, _)| position)
        .collect()
}

/// The reference to `name` on the relation of `side` that has it as a field or, failing that,
/// as a metric exposed on it.
fn side_reference(
    side: UsingSide<'_>,
    name: &QueryUsingName,
    resolver: &mut Resolver<'_>,
) -> Result<Expression, BindError> {
    let reference = |qualifier: Option<&Identifier>| Reference {
        qualifier: qualifier.cloned(),
        name: name.name.clone(),
    };
    if let Some(position) = side_fields(side, name, resolver).first() {
        return Ok(Expression::Reference(reference(side.names.get(*position))));
    }
    for (scope, written) in side.scopes.iter().zip(side.names) {
        let candidate = reference(Some(written));
        let found = resolver.scoped_expression_reference(
            NameScope::Relations(std::slice::from_ref(scope)),
            &candidate,
            Position::Field,
        );
        if found.is_some() {
            return Ok(Expression::Reference(candidate));
        }
    }
    let qualifier = match side.names {
        [only] => Some(only),
        _ => None,
    };
    Err(expression_not_found(
        &reference(qualifier),
        ExpectedKind::Field,
        NameScope::Relations(side.scopes),
        &name.origin,
        resolver,
    ))
}

/// `EQRY-05` for the `USING` name `name`, which two relations of one input share.
fn ambiguous(name: &QueryUsingName) -> BindError {
    BindDiagnostic::new(
        BindCode::AmbiguousUsingName,
        format!(
            "the USING name `{}` is a field of two relations of one input of its join; write \
             the join with ON",
            name.name.text()
        ),
        &name.origin,
    )
    .into()
}
