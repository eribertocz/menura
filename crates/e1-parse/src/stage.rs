//! The E1 stage function: envelope, JSON Schema, then the tree of the SQL form, or the filter
//! members, filter texts, filter count, empty query and tree of the wide-table form, in the
//! order of E2-5 rows 0b to 2.

use menura_contracts::types::common::ResultBinding;
use menura_contracts::types::query::{QueryDocument, QueryForm, WideTableQuery};
use menura_contracts::{IncomingContract, decode};
use menura_representations::query_tree::QueryTree;
use menura_representations::time::{QueryTime, TimeZoneName};

use crate::aliases::check_aliases;
use crate::envelope::check_envelope;
use crate::error::{ParseError, ParseErrorCode, ParseWarning};
use crate::filters::{check_filter_count, check_filter_members, parse_filters};
use crate::pointer::{QUERY, SQL};
use crate::reference_time::read_reference_time;
use crate::sql::sql_tree;
use crate::time_zone::local_date;
use crate::tree::wide_table_tree;
use crate::warnings::former_name_warnings;

/// A query E1 accepts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedQuery {
    /// The query tree (E1-5).
    pub tree: QueryTree,
    /// The `WQRY-01` warnings (E1-2.4), then the `WQRY-03` warnings (MDL-2.6), then the
    /// `WQRY-02` warning (QRY-3.5).
    pub warnings: Vec<ParseWarning>,
}

/// Parses the text of a query document into its query tree (E1-1).
///
/// E1 checks the envelope and the shape only; every check that needs the model runs in E2.
///
/// ```
/// use menura_e1_parse::parse_query;
/// let parsed = parse_query(r#"{
///     "contract": "menura.query", "contract_version": "1.1.0", "time_zone": "UTC",
///     "query": {"dimensions": ["orders.region"], "metrics": ["revenue"]}
/// }"#);
/// assert_eq!(parsed.map(|parsed| parsed.tree.columns().iter().count()).ok(), Some(2));
/// ```
///
/// # Errors
///
/// The first error, in this order (E2-5 rows 0b to 2): not JSON (`E_INVALID_QUERY`), `EQRY-08`,
/// `EQRY-01`, `EQRY-02`, `EQRY-06`, the JSON Schema with an `alias` that contains a control
/// character and the range of `reference_time` (`E_INVALID_QUERY`, QRY-2, E1-2.2), then the
/// filter text (`E0F-01`, `E0F-02`) and `E_EMPTY_AGGREGATION_QUERY` for the wide-table form,
/// or the SQL text (`EQRY-05`, `E0F-02`, `EQRY-13`, E1-4.11) for the SQL form. An error after the JSON Schema carries the `WQRY-01`
/// warnings of the query (E1-2.4), which E1 reports for every query that passes the schema.
pub fn parse_query(text: &str) -> Result<ParsedQuery, ParseError> {
    parse_query_with_binding(text, ResultBinding::Sql)
}

/// Parses the text of a query document into its query tree (E1-1), for a plan whose output
/// names follow the result binding `binding` (QRY-8). [`parse_query`] is this function under
/// the SQL result binding.
///
/// ```
/// use menura_contracts::types::common::ResultBinding;
/// use menura_e1_parse::parse_query_with_binding;
/// let sql = r#"{"contract": "menura.query", "contract_version": "1.4.0", "time_zone": "UTC",
///     "sql": "SELECT o.region FROM shop.orders AS o"}"#;
/// let error = parse_query_with_binding(sql, ResultBinding::Json).unwrap_err();
/// assert_eq!((error.code.as_str(), error.pointer.as_str()), ("E_INVALID_QUERY", "/sql"));
/// ```
///
/// # Errors
///
/// The errors of [`parse_query`], in its order; under the JSON result binding, a query of the
/// SQL form is also `E_INVALID_QUERY` at `/sql`, right after the JSON Schema and the check of
/// the filter members (QRY-8.5, E2-5 row 1).
pub fn parse_query_with_binding(
    text: &str,
    binding: ResultBinding,
) -> Result<ParsedQuery, ParseError> {
    let contract = IncomingContract::Query;
    let document = contract.parse_json(text)?;
    check_envelope(&document)?;
    contract.validate(&document)?;
    check_aliases(&document)?;
    let query: QueryDocument = decode(contract, &document)?;
    let time = query_time(&query)?;
    let warnings = former_name_warnings(&query);
    match query_tree(&query, time, binding) {
        Ok(tree) => Ok(ParsedQuery { tree, warnings }),
        Err(error) => Err(error.with_warnings(warnings)),
    }
}

/// The query tree of `query`, which passed the envelope and the JSON Schema, in the order of
/// E2-5 rows 1 to 2: the result binding of the SQL form (QRY-8.5) and its SQL text (E1-4); or
/// the filter members (E1-3.4), the filter texts (E1-3.2), the filter count (row 1a) and the
/// empty query of the wide-table form.
fn query_tree(
    query: &QueryDocument,
    time: QueryTime,
    binding: ResultBinding,
) -> Result<QueryTree, ParseError> {
    let wide_table = match &query.form {
        QueryForm::WideTable(wide_table) => wide_table,
        QueryForm::Sql(sql) => {
            if binding == ResultBinding::Json {
                return Err(ParseError::new(
                    ParseErrorCode::InvalidQuery,
                    SQL,
                    "a query of the SQL form has the SQL result binding only; compile it with \
                     `result_binding: sql`, or write it in the wide-table form"
                        .to_owned(),
                ));
            }
            return sql_tree(sql, time);
        }
    };
    check_filter_members(wide_table)?;
    let filters = parse_filters(wide_table)?;
    check_filter_count(wide_table)?;
    if is_empty_aggregation(wide_table) {
        return Err(ParseError::new(
            ParseErrorCode::EmptyAggregationQuery,
            QUERY,
            "the query has no dimensions and no metrics; request at least one".to_owned(),
        ));
    }
    wide_table_tree(wide_table, time, filters, binding)
}

fn is_empty_aggregation(query: &WideTableQuery) -> bool {
    query.dimensions.as_ref().is_none_or(Vec::is_empty)
        && query.metrics.as_ref().is_none_or(Vec::is_empty)
}

fn query_time(query: &QueryDocument) -> Result<QueryTime, ParseError> {
    let reference_time = query
        .reference_time
        .as_deref()
        .map(|text| {
            read_reference_time(text).ok_or_else(|| {
                ParseError::new(
                    ParseErrorCode::InvalidQuery,
                    "/reference_time",
                    format!(
                        "the reference time `{text}` has a year outside 0001-9999, as written \
                         or in UTC"
                    ),
                )
            })
        })
        .transpose()?;
    let reference_date = reference_time
        .as_ref()
        .and_then(|reference| local_date(reference, &query.time_zone));
    Ok(QueryTime {
        time_zone: TimeZoneName::new(&query.time_zone),
        reference_time,
        reference_date,
    })
}
