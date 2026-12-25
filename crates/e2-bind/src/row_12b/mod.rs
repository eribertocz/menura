//! Row 12b of E2-5, in its order: the type of each SQL `SELECT` item over `AGG(…)` terms
//! (`E0F-03` to `E0F-09`, E1-4.2), the type of each filter (`E0F-03` to `E0F-09`, E2-3.6),
//! `E2-01`, `EQRY-09`, `EQRY-10`, `EQRY-11`, `EQRY-12`, `EQRY-03`, the checks of `grouping_sets`
//! (`EQRY-10`, `EQRY-05`, SQG-9.4), `E_INVALID_QUERY` (a relative
//! range outside the years 0001–9999), `EQRY-04`, `EQRY-14`. Each check runs over every element
//! before the next one.

mod date_range;
mod filter_types;
mod grouping_sets;
mod item_types;
mod joined_metrics;
mod model_now;
mod order;
mod paths;
mod rankings;
mod time_fields;

use std::collections::BTreeMap;

use menura_contracts::types::common::Grain;
use menura_model::expression::DateValue;
use menura_model::internal_model::{FieldPath, InternalModel};
use menura_representations::bound_query::{BoundFilter, BoundOrderItem, BoundRanking};
use menura_representations::grouping::GroupingSets;
use menura_representations::origin::QueryLocation;
use menura_representations::query_tree::QueryTree;

use crate::authorized_query::AuthorizedQuery;
use crate::error::BindError;

pub(crate) use date_range::resolve_date_range;

/// What row 12b binds: the grain of each dimension field, the ordering terms, the `rankings`
/// entries and the grouping sets of the wide-table extension `grouping_sets` (SQG-9).
pub(crate) struct Row12bBindings {
    pub(crate) grains: BTreeMap<FieldPath, Grain>,
    pub(crate) order: Vec<BoundOrderItem>,
    pub(crate) rankings: Vec<BoundRanking>,
    pub(crate) grouping: Option<GroupingSets>,
}

/// The conditions typed as filters, in query order, each with where its located literals are
/// written: the `ON` condition of each join (SQJ-2.5, SQJ-3.5), then the filters (E2-3.6).
fn typed_conditions<'query>(
    query: &'query AuthorizedQuery,
    tree: &'query QueryTree,
) -> Vec<(&'query BoundFilter, &'query [QueryLocation])> {
    let mut conditions = Vec::new();
    if let Some(joins) = &query.joins {
        for index in joins.bound.order() {
            let Some(Some(condition)) = joins.conditions.get(index) else {
                continue;
            };
            let literals = tree
                .joins()
                .get(index)
                .and_then(|join| join.condition.as_ref())
                .map_or(&[][..], |written| written.literal_origins.as_slice());
            conditions.push((condition, literals));
        }
    }
    for (index, filter) in query.filters.iter().enumerate() {
        let literals = tree
            .filters()
            .get(index)
            .map_or(&[][..], |written| written.literal_origins.as_slice());
        conditions.push((filter, literals));
    }
    conditions
}

/// Row 12b over `query`, with the ordering terms, the limit, the `rankings` entries and the
/// time of `tree`. `EQRY-10` runs over the ordering terms, then over the `rankings` entries,
/// which follow `limit` in query order (E2-5.3, RNK-8.1.2).
pub(crate) fn check_row_12b(
    model: &InternalModel,
    tree: &QueryTree,
    query: &AuthorizedQuery,
    reference_date: Option<DateValue>,
) -> Result<Row12bBindings, BindError> {
    item_types::check_item_types(model, &query.columns, tree.columns())?;
    filter_types::check_filter_types(model, &typed_conditions(query, tree))?;
    time_fields::check_time_fields(model, query)?;
    let grains = time_fields::assign_time_grains(query)?;
    let keys = order::output_keys(&query.columns, tree.rankings());
    let order = order::bind_order(&keys, tree.order())?;
    let rankings = rankings::resolve_rankings(&keys, tree.rankings())?;
    date_range::check_order_of_bounds(query.date_range.as_ref())?;
    paths::check_paths(model, &query.paths)?;
    date_range::check_reference_time(model, query, tree.time().reference_time.is_some())?;
    let grouping = grouping_sets::resolve_grouping_sets(
        &query.columns,
        &keys,
        tree.grouping_extension(),
        tree.rankings(),
    )?;
    date_range::check_range_years(query.date_range.as_ref(), reference_date)?;
    order::check_limit(&query.columns, &order, tree.limit())?;
    order::check_grouping_limit(&query.columns, &order, tree.limit(), tree.grouping())?;
    grouping_sets::check_grouping_output_limit(
        &query.columns,
        &order,
        tree.limit(),
        grouping.as_ref(),
    )?;
    rankings::check_rank_references(&query.columns, &rankings)?;
    joined_metrics::check_joined_metrics(
        model,
        &query.columns,
        query.joins.as_ref().map(|joins| &joins.bound),
    )?;
    Ok(Row12bBindings {
        grains,
        order,
        rankings: rankings::bound_rankings(rankings),
        grouping,
    })
}
