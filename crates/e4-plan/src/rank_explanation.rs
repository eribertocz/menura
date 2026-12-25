//! The `RNK-6.5` decisions of a query with `rankings` (PLN-7.3): one per entry, in index order,
//! after every other decision of E4.

use menura_contracts::types::common::{Decision, Step};
use menura_contracts::types::query::{Direction, NullsOrder, RankMethod};
use menura_representations::bound_query::{BoundDimension, BoundMetric, BoundQuery, BoundRanking};
use menura_representations::columns::{Columns, OutputColumn};

/// One `RNK-6.5` decision per `rankings` entry of `query`, in index order, about the rank
/// output `output:<name>` as the query writes it (PLN-7.2, RNK-6.5). Its `decision` names the
/// method and whether the entry removes rows; its `reason` names the `partition_by` outputs and
/// each `order_by` output with its direction and NULL placement, never the `keep` value
/// (PLN-4.2).
#[must_use]
pub fn ranking_explanation(query: &BoundQuery) -> Vec<Decision> {
    query
        .rankings()
        .iter()
        .map(|ranking| {
            let mut entry = Decision::new(
                Step::E4,
                decision(ranking),
                reason(ranking, query.columns()),
            );
            entry.code = Some("RNK-6.5".to_owned());
            entry.subject = Some(format!("output:{}", ranking.output_name.as_str()));
            entry
        })
        .collect()
}

/// `rank, keeps the first rows` or `rank, removes no rows`, with `dense_rank` for that method.
fn decision(ranking: &BoundRanking) -> String {
    let method = match ranking.method {
        RankMethod::Rank => "rank",
        RankMethod::DenseRank => "dense_rank",
    };
    let effect = if ranking.keep.is_some() {
        "keeps the first rows"
    } else {
        "removes no rows"
    };
    format!("{method}, {effect}")
}

/// The partition and order outputs of `ranking`, by their output names in `columns`.
fn reason(ranking: &BoundRanking, columns: &Columns<BoundDimension, BoundMetric>) -> String {
    let partition: Vec<&str> = ranking
        .partition_by
        .iter()
        .filter_map(|position| output_name(columns, *position))
        .collect();
    let order: Vec<String> = ranking
        .order
        .iter()
        .filter_map(|item| {
            let name = output_name(columns, item.column)?;
            let direction = match item.direction {
                Direction::Asc => "ascending",
                Direction::Desc => "descending",
            };
            let nulls = match item.nulls {
                NullsOrder::First => "NULLs first",
                NullsOrder::Last => "NULLs last",
            };
            Some(format!("{name} {direction}, {nulls}"))
        })
        .collect();
    let groups = if partition.is_empty() {
        "the whole result is one partition".to_owned()
    } else {
        format!("partitioned by {}", partition.join(", "))
    };
    format!(
        "{groups}; ranked by {} over the result rows, before order_by and limit",
        order.join("; ")
    )
}

/// The output name of the column at `position`.
fn output_name(columns: &Columns<BoundDimension, BoundMetric>, position: usize) -> Option<&str> {
    columns.get(position).map(|column| match column {
        OutputColumn::Dimension(dimension) => dimension.output_name.as_str(),
        OutputColumn::Metric(metric) => metric.output_name.as_str(),
    })
}

#[cfg(test)]
mod tests {
    use menura_contracts::types::query::RankMethod;
    use menura_representations::bound_query::BoundRanking;
    use menura_representations::names::OutputName;
    use menura_representations::origin::QueryLocation;

    use super::decision;

    fn ranking(method: RankMethod, keep: Option<u64>) -> BoundRanking {
        BoundRanking {
            output_name: OutputName::new("position"),
            partition_by: Vec::new(),
            order: Vec::new(),
            method,
            keep,
            origin: QueryLocation::new("/query/nonportable_extensions/0", None),
        }
    }

    #[test]
    fn rnk_6_5_decision_names_the_method_and_whether_rows_are_removed() {
        let cases = [
            (RankMethod::Rank, Some(3), "rank, keeps the first rows"),
            (RankMethod::Rank, None, "rank, removes no rows"),
            (
                RankMethod::DenseRank,
                Some(1),
                "dense_rank, keeps the first rows",
            ),
            (RankMethod::DenseRank, None, "dense_rank, removes no rows"),
        ];
        for (method, keep, expected) in cases {
            assert_eq!(decision(&ranking(method, keep)), expected);
        }
    }
}
