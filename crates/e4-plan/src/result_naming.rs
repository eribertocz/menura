//! The names of the output columns of the plan (E4-9.3): the result names of the query's
//! result binding (QRY-8.1, QRY-8.3), and the check of the JSON result binding (QRY-8.4).

use std::collections::BTreeSet;

use menura_contracts::normalize_unquoted_identifier;
use menura_contracts::types::common::ResultBinding;
use menura_representations::bound_query::BoundQuery;
use menura_representations::names::ColumnName;
use menura_representations::origin::QueryLocation;
use menura_representations::result_names::{ResultName, first_repeated_name};

use crate::error::PlanError;

/// The prefix of the internal name of an output column whose result name another output
/// column shares.
const INTERNAL_PREFIX: &str = "menura_output_";

/// Row 17a of E2-5, before every other check of E4: under the JSON result binding, the first
/// pair of equal result names is `E_NAME_COLLISION`, located at the later output (QRY-8.4,
/// E4-9.3). Under the SQL result binding it reports nothing.
///
/// ```
/// use menura_e4_plan::check_result_names;
/// # use menura_representations::bound_query::{BoundQuery, BoundQueryParts};
/// # use menura_representations::columns::Columns;
/// # use menura_representations::time::{QueryTime, TimeZoneName};
/// # let time = QueryTime { time_zone: TimeZoneName::new("UTC"), reference_time: None,
/// #     reference_date: None };
/// let query = BoundQuery::new(Columns::in_select_order(Vec::new()), time,
///     BoundQueryParts::default());
/// assert!(check_result_names(&query).is_ok());
/// ```
///
/// # Errors
///
/// [`PlanError::NameCollision`] for that pair.
pub fn check_result_names(query: &BoundQuery) -> Result<(), PlanError> {
    if query.result_binding() != ResultBinding::Json {
        return Ok(());
    }
    let names = query.result_names();
    match first_repeated_name(&names) {
        Some((_, later)) => Err(PlanError::NameCollision {
            name: names
                .get(later)
                .map_or_else(String::new, |name| name.name.clone()),
            location: query
                .output_location(later)
                .unwrap_or_else(|| QueryLocation::new("/query", None)),
        }),
        None => Ok(()),
    }
}

/// The name of each output column of the plan, in output order, rank outputs excluded: its
/// result name when every result name of the query is distinct, compared as E2-5.5 states.
/// When two output columns share a result name (QRY-8.1), every output column gets an internal
/// name, distinct from every result name and from the other internal names, so that no column
/// of the plan is ambiguous; E6 names each result column by its result name (E6-4.16).
pub(crate) fn plan_column_names(query: &BoundQuery) -> Vec<ColumnName> {
    let names = query.result_names();
    let count = query.columns().iter().count();
    if first_repeated_name(&names).is_none() {
        return names
            .iter()
            .take(count)
            .map(|name| ColumnName::new(&name.name))
            .collect();
    }
    let mut taken: BTreeSet<String> = names.iter().map(ResultName::key).collect();
    (1..=count)
        .map(|position| {
            let mut candidate = format!("{INTERNAL_PREFIX}{position}");
            while !taken.insert(normalize_unquoted_identifier(&candidate)) {
                candidate.push('_');
            }
            ColumnName::new(&candidate)
        })
        .collect()
}
