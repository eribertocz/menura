//! The `Rank` node of a query with `rankings` and the `Filter` of its `keep` values (RNK-6.1,
//! RNK-6.2), between the `Project` of the output columns and `Sort` (E4-9).

use menura_contracts::types::common::{IntegerBits, LogicalType};
use menura_model::expression::{BinaryOperator, Expression, IntegerLiteral, Literal};
use menura_representations::bound_query::{BoundQuery, BoundRanking};
use menura_representations::logical_plan::{
    Operation, OutputSchema, PlanNode, RankColumn, SchemaColumn, SortItem,
};
use menura_representations::names::ColumnName;
use menura_representations::origin::Origin;

use crate::columns::column_reference;
use crate::dimensions::at;
use crate::error::{InvariantViolation, PlanError};

/// `input`, the `Project` of the output columns in output order, followed by one `Rank` with
/// every `rankings` entry of `query` in index order, then, when an entry has `keep`, one
/// `Filter` whose predicate is the conjunction, in index order, of `rank ≤ N` for each such
/// entry (RNK-6.1). `input` unchanged when the query has no `rankings`.
///
/// # Errors
///
/// An internal error when an entry names an output position `input` does not have.
pub(crate) fn rank(query: &BoundQuery, input: PlanNode) -> Result<PlanNode, PlanError> {
    let Some(first) = query.rankings().first() else {
        return Ok(input);
    };
    let rankings = query
        .rankings()
        .iter()
        .map(|ranking| rank_column(ranking, input.schema()))
        .collect::<Result<Vec<_>, _>>()?;
    let mut columns = input.schema().columns().to_vec();
    columns.extend(rankings.iter().map(|ranking| SchemaColumn {
        name: ranking.name.clone(),
        logical_type: rank_type(),
        nullable: false,
    }));
    let schema = OutputSchema::new(columns);
    let ranked = PlanNode::new(
        Operation::Rank {
            input: Box::new(input),
            rankings,
        },
        schema.clone(),
        Origin::Query(first.origin.clone()),
    );
    keep(query, ranked, schema)
}

/// The type of every rank column: a 64-bit signed integer (RNK-4.4).
fn rank_type() -> LogicalType {
    LogicalType::Integer {
        bits: IntegerBits::SixtyFour,
        signed: true,
    }
}

/// The rank column of `ranking` over the columns `input`: its partition and order outputs are
/// the columns at their output positions.
fn rank_column(ranking: &BoundRanking, input: &OutputSchema) -> Result<RankColumn, PlanError> {
    let column = |position: usize| {
        input
            .columns()
            .get(position)
            .map(|column| column.name.clone())
            .ok_or_else(|| at(InvariantViolation::UnknownOrderColumn, &ranking.origin))
    };
    let partition_by = ranking
        .partition_by
        .iter()
        .map(|position| column(*position))
        .collect::<Result<_, _>>()?;
    let order_by = ranking
        .order
        .iter()
        .map(|item| {
            Ok(SortItem {
                column: column(item.column)?,
                direction: item.direction,
                nulls: item.nulls,
            })
        })
        .collect::<Result<_, PlanError>>()?;
    Ok(RankColumn {
        name: ColumnName::new(ranking.output_name.as_str()),
        partition_by,
        order_by,
        method: ranking.method,
    })
}

/// `ranked` under the `Filter` of every `keep` of `query`, in index order, located at the
/// first entry with `keep`; `ranked` unchanged when no entry has one (RNK-6.1, RNK-4.7).
fn keep(query: &BoundQuery, ranked: PlanNode, schema: OutputSchema) -> Result<PlanNode, PlanError> {
    let mut predicate: Option<Expression> = None;
    let mut origin = None;
    for ranking in query.rankings() {
        let Some(rows) = ranking.keep else {
            continue;
        };
        let fail = |violation| at(violation, &ranking.origin);
        let limit = IntegerLiteral::new(&rows.to_string())
            .ok_or_else(|| fail(InvariantViolation::UntypedExpression))?;
        let condition = Expression::Binary {
            operator: BinaryOperator::LessOrEqual,
            left: Box::new(column_reference(ranking.output_name.as_str()).map_err(fail)?),
            right: Box::new(Expression::Literal(Literal::Integer(limit))),
        };
        predicate = Some(match predicate {
            Some(previous) => Expression::Binary {
                operator: BinaryOperator::And,
                left: Box::new(previous),
                right: Box::new(condition),
            },
            None => condition,
        });
        origin.get_or_insert_with(|| ranking.origin.clone());
    }
    Ok(match (predicate, origin) {
        (Some(predicate), Some(origin)) => PlanNode::new(
            Operation::Filter {
                input: Box::new(ranked),
                predicate,
            },
            schema,
            Origin::Query(origin),
        ),
        _ => ranked,
    })
}
