//! Filter texts parsed as expressions of the E0F-2 language (E1-3.2), and the members and
//! count of the query's own filters (E1-3.4).

use menura_contracts::types::query::WideTableQuery;
use menura_expressions::{ExpressionCode, WindowedCall, parse_filter};
use menura_representations::origin::QueryLocation;
use menura_representations::query_tree::{QueryFilter, QueryWindowedCall};

use crate::error::{ParseError, ParseErrorCode};
use crate::pointer::{self, FILTER, FILTERS};

/// `E_INVALID_QUERY` at `/query/filter` for a query with both the deprecated `filter` and
/// `filters`, whatever their contents (QRY-3.5, E1-3.4), checked right after the JSON Schema.
///
/// # Errors
///
/// That error, when `query` has both members.
pub(crate) fn check_filter_members(query: &WideTableQuery) -> Result<(), ParseError> {
    if query.filter.is_some() && query.filters.is_some() {
        return Err(ParseError::new(
            ParseErrorCode::InvalidQuery,
            FILTER,
            "the query has both `filter` and `filters`; `filter` is deprecated, write its text \
             as the one entry of `filters`"
                .to_owned(),
        ));
    }
    Ok(())
}

/// `E_DEFERRED_MULTIPLE_FILTERS` at the second entry of the query's own `filters` when it has
/// two or more (QRY-3.4, E1-3.4, E2-5 row 1a); the extension `filters` never count.
///
/// # Errors
///
/// That error, when the query's `filters` has two or more entries.
pub(crate) fn check_filter_count(query: &WideTableQuery) -> Result<(), ParseError> {
    match query.filters.as_deref() {
        Some([_, _, ..]) => Err(ParseError::new(
            ParseErrorCode::DeferredMultipleFilters,
            &pointer::item(FILTERS, 1),
            "the query has two or more `filters` entries, which Apache Ossie defers; write one \
             filter, or put the others in the extension `filters`"
                .to_owned(),
        )),
        _ => Ok(()),
    }
}

/// The filter texts of the query's own filters, each with its location: the entries of
/// `filters` in index order, or the deprecated `filter`, read as one entry (QRY-3.5).
fn own_filters(query: &WideTableQuery) -> impl Iterator<Item = (String, &String)> {
    let listed = query
        .filters
        .iter()
        .flatten()
        .enumerate()
        .map(|(index, text)| (pointer::item(FILTERS, index), text));
    query
        .filter
        .iter()
        .map(|text| (FILTER.to_owned(), text))
        .chain(listed)
}

/// Parses the query's own filters, then each extension `filters` item in index order, and
/// returns them in that order (E1-3.2).
///
/// # Errors
///
/// The first filter text that does not parse (`E0F-01`) or uses a construct outside the subset
/// (`E0F-02`), located at that filter. A windowed call is not outside the subset here: it is
/// kept in [`QueryFilter::windowed_calls`] for E2-5 row 7 (E1-3.2).
pub(crate) fn parse_filters(query: &WideTableQuery) -> Result<Vec<QueryFilter>, ParseError> {
    let extension_filters = query
        .nonportable_extensions
        .iter()
        .flatten()
        .enumerate()
        .flat_map(|(index, extension)| {
            extension
                .data
                .filters
                .iter()
                .flatten()
                .enumerate()
                .map(move |(item, text)| {
                    (
                        pointer::item(&pointer::extension_member(index, "filters"), item),
                        text,
                    )
                })
        });
    own_filters(query)
        .chain(extension_filters)
        .map(|(location, text)| parse_filter_text(&location, text))
        .collect()
}

fn parse_filter_text(location: &str, text: &str) -> Result<QueryFilter, ParseError> {
    match parse_filter(text) {
        Ok(filter) => Ok(QueryFilter {
            expression: filter.expression,
            windowed_calls: filter
                .windowed_calls
                .iter()
                .map(|call| windowed_call(text, call))
                .collect(),
            origin: QueryLocation::new(location, None),
            literal_origins: Vec::new(),
        }),
        Err(error) => {
            let code = match error.code() {
                ExpressionCode::Unparsable => ParseErrorCode::E0f01,
                ExpressionCode::OutsideSubset => ParseErrorCode::E0f02,
            };
            Err(ParseError::new(
                code,
                location,
                format!("the filter `{text}` is not accepted: {}", error.kind()),
            ))
        }
    }
}

/// `call` with the text of `filter` it spans.
fn windowed_call(filter: &str, call: &WindowedCall) -> QueryWindowedCall {
    QueryWindowedCall {
        text: filter
            .get(call.span.start..call.span.end)
            .unwrap_or_default()
            .to_owned(),
    }
}
