//! The `USING` list of a join (SQJ-2.9): `USING ( column { , column } )`. A name written twice,
//! compared after the upper-case mapping of E0D-1.1, is a statement-level construct outside the
//! subset (SQJ-2.15).

use crate::sql::cursor;
use menura_contracts::normalize_unquoted_identifier;
use menura_representations::query_tree::{QueryUsing, QueryUsingName};

use super::lexer::Token;
use super::position::{Failure, location, outside_subset, unparsable};
use super::relation::identifier;

/// Reads the `USING` list whose keyword is `tokens[keyword]`; the tokens of the clause end
/// before `stop`, and `after` is the offset where the clause ends. Returns the list and the
/// index after its closing parenthesis.
///
/// # Errors
///
/// `EQRY-05` for a list that does not parse, and for the second of two equal names.
pub(super) fn using_list(
    sql: &str,
    tokens: &[Token],
    keyword: usize,
    stop: usize,
    after: usize,
) -> Result<(QueryUsing, usize), Failure> {
    let token = |index: usize| (index < stop).then(|| tokens.get(index)).flatten();
    let offset = |index: usize| token(index).map_or(after, |found| found.start);
    let open = cursor::next(keyword);
    if !token(open).is_some_and(|found| found.is_symbol('(')) {
        return Err(unparsable(sql, offset(open), "expected `(` after USING"));
    }
    let mut names: Vec<QueryUsingName> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    let mut index = cursor::next(open);
    loop {
        let name = token(index)
            .and_then(|found| identifier(sql, found))
            .ok_or_else(|| unparsable(sql, offset(index), "expected a column name in USING"))?;
        let normalized = normalize_unquoted_identifier(name.text());
        if seen.contains(&normalized) {
            return Err(outside_subset(
                sql,
                offset(index),
                &format!("the name `{normalized}` written twice in USING"),
            ));
        }
        seen.push(normalized);
        names.push(QueryUsingName {
            name,
            origin: location(sql, offset(index)),
        });
        index = cursor::next(index);
        match token(index) {
            Some(found) if found.is_symbol(',') => index = cursor::next(index),
            Some(found) if found.is_symbol(')') => break,
            _ => {
                return Err(unparsable(
                    sql,
                    offset(index),
                    "expected `,` or `)` in USING",
                ));
            }
        }
    }
    let using = QueryUsing {
        names,
        origin: location(sql, offset(keyword)),
    };
    Ok((using, cursor::next(index)))
}
