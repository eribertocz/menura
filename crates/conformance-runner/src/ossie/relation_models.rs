//! The models that the relations of a Layer 2 query name (CS-4.4, "Relations"): the first part
//! of each relation name `<model name>.<dataset name>` written where a query reads a relation.

use std::collections::BTreeSet;

/// A token of a query, outside comments and quoted text.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Token {
    /// A word or a qualified name, such as `FROM` or `scott_model.emp`.
    Word(String),
    Comma,
    Open,
    Close,
}

/// What the scanner knows of one level of parentheses.
#[derive(Debug)]
struct Level {
    /// Whether the level is a query: the top level, or a parenthesis whose first word is
    /// `SELECT` or `WITH`. Only in a query does `FROM` introduce relations.
    query: bool,
    /// Whether no word has been read at this level yet.
    fresh: bool,
    /// Whether the level is in its `FROM` clause, where a `,` introduces another relation.
    in_from: bool,
}

impl Level {
    fn new(query: bool) -> Self {
        Self {
            query,
            fresh: true,
            in_from: false,
        }
    }
}

/// The words that end the `FROM` clause of a query.
const CLAUSE_WORDS: [&str; 14] = [
    "SELECT",
    "WHERE",
    "GROUP",
    "HAVING",
    "ORDER",
    "LIMIT",
    "OFFSET",
    "QUALIFY",
    "WINDOW",
    "UNION",
    "INTERSECT",
    "EXCEPT",
    "ON",
    "USING",
];

/// The models that the relations of `sql` name: the first part of each relation name, the text
/// before its first `.`, or the whole name when it has one part, except the names of the common
/// table expressions the query defines. A relation name is the name written after `FROM` or
/// `JOIN`, or after a `,` of a `FROM` clause, at any depth; a `FROM` inside an expression, such
/// as `EXTRACT(YEAR FROM e.hiredate)` or `IS NOT DISTINCT FROM g.job`, introduces none. Quoted
/// identifiers are not read.
pub(crate) fn relation_models(sql: &str) -> BTreeSet<String> {
    let tokens = tokens(sql);
    let local = common_table_names(&tokens);
    relation_names(&tokens)
        .into_iter()
        .map(|name| name.split('.').next().unwrap_or_default().to_owned())
        .filter(|model| !local.contains(&model.to_ascii_uppercase()))
        .collect()
}

/// The relation names of `tokens`, in order.
fn relation_names(tokens: &[Token]) -> Vec<String> {
    let mut names = Vec::new();
    let mut levels = vec![Level::new(true)];
    let mut expect_relation = false;
    let mut previous_word = String::new();
    for token in tokens {
        expect_relation = match token {
            Token::Open => {
                levels.push(Level::new(false));
                false
            }
            Token::Close => {
                if levels.len() > 1 {
                    levels.pop();
                }
                false
            }
            Token::Comma => levels.last().is_some_and(|level| level.in_from),
            Token::Word(word) => {
                let upper = word.to_ascii_uppercase();
                let next = if expect_relation && upper == "LATERAL" {
                    true
                } else if expect_relation {
                    names.push(word.clone());
                    false
                } else {
                    levels
                        .last_mut()
                        .is_some_and(|level| read_word(level, &upper, &previous_word))
                };
                previous_word = upper;
                next
            }
        };
    }
    names
}

/// Updates `level` with the word `upper`, which follows `previous_word`, and returns whether a
/// relation name follows it: it is `FROM` or `JOIN` of a query level.
fn read_word(level: &mut Level, upper: &str, previous_word: &str) -> bool {
    if level.fresh {
        level.fresh = false;
        level.query = level.query || upper == "SELECT" || upper == "WITH";
    }
    if level.query && is_relation_keyword(upper, previous_word) {
        level.in_from = true;
        return true;
    }
    if CLAUSE_WORDS.contains(&upper) {
        level.in_from = false;
    }
    false
}

/// Whether `upper`, after `previous_word`, introduces a relation: `JOIN`, or `FROM` that is not
/// part of `IS [NOT] DISTINCT FROM`.
fn is_relation_keyword(upper: &str, previous_word: &str) -> bool {
    upper == "JOIN" || (upper == "FROM" && previous_word != "DISTINCT")
}

/// The names, in upper case, of the common table expressions of `tokens`: each word followed by
/// `AS (`.
fn common_table_names(tokens: &[Token]) -> BTreeSet<String> {
    tokens
        .windows(3)
        .filter_map(|window| match window {
            [Token::Word(name), Token::Word(keyword), Token::Open]
                if keyword.eq_ignore_ascii_case("AS") =>
            {
                Some(name.to_ascii_uppercase())
            }
            _ => None,
        })
        .collect()
}

/// The tokens of `sql`, without comments and quoted text.
fn tokens(sql: &str) -> Vec<Token> {
    let mut tokens = Vec::new();
    let mut word = String::new();
    let mut characters = sql.chars().peekable();
    while let Some(character) = characters.next() {
        if character.is_ascii_alphanumeric() || character == '_' || character == '.' {
            word.push(character);
            continue;
        }
        if !word.is_empty() {
            tokens.push(Token::Word(std::mem::take(&mut word)));
        }
        match character {
            '-' if characters.peek() == Some(&'-') => {
                characters
                    .by_ref()
                    .take_while(|next| *next != '\n')
                    .for_each(drop);
            }
            '/' if characters.peek() == Some(&'*') => skip_block_comment(&mut characters),
            '\'' | '"' => skip_quoted(&mut characters, character),
            '(' => tokens.push(Token::Open),
            ')' => tokens.push(Token::Close),
            ',' => tokens.push(Token::Comma),
            _ => {}
        }
    }
    if !word.is_empty() {
        tokens.push(Token::Word(word));
    }
    tokens
}

fn skip_block_comment(characters: &mut impl Iterator<Item = char>) {
    let mut previous = ' ';
    characters.next();
    for character in characters.by_ref() {
        if previous == '*' && character == '/' {
            return;
        }
        previous = character;
    }
}

/// Skips quoted text up to its closing `quote`; a doubled quote is part of the text.
fn skip_quoted(characters: &mut std::iter::Peekable<impl Iterator<Item = char>>, quote: char) {
    while let Some(character) = characters.next() {
        if character == quote {
            if characters.peek() == Some(&quote) {
                characters.next();
            } else {
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn models(sql: &str) -> Vec<String> {
        relation_models(sql).into_iter().collect()
    }

    #[test]
    fn cs_4_4_the_relations_of_a_query_name_their_model_by_their_first_part() {
        assert_eq!(
            models("SELECT AGG(sum_sal) FROM scott_model.emp WHERE deptno = 30"),
            ["scott_model"]
        );
        assert_eq!(
            models(
                "SELECT a.k FROM natural_model.a a\n  NATURAL JOIN natural_model.b b\n  JOIN scott_model.dept d ON a.k = d.deptno"
            ),
            ["natural_model", "scott_model"]
        );
        assert_eq!(
            models("SELECT 1 FROM m.a AS x, n.b y, (SELECT 1 FROM o.c) z"),
            ["m", "n", "o"]
        );
        assert_eq!(
            models(
                "WITH t AS (SELECT sum_sal FROM scott_model.emp)\nSELECT b.sal FROM t NATURAL JOIN (SELECT 2 AS sal) b"
            ),
            ["scott_model"]
        );
    }

    #[test]
    fn cs_4_4_a_qualified_column_after_from_inside_an_expression_is_no_relation() {
        assert_eq!(
            models(
                "SELECT EXTRACT(YEAR FROM e.hiredate), TRIM(BOTH FROM e.ename) FROM m.emp e WHERE e.job IS NOT DISTINCT FROM g.job"
            ),
            ["m"]
        );
        assert_eq!(
            models("SELECT 'FROM x.y' -- FROM c.d\n/* JOIN p.q */ FROM m.emp"),
            ["m"]
        );
        assert!(models("SELECT 1").is_empty());
        assert_eq!(models("SELECT ename FROM emp"), ["emp"]);
        assert_eq!(
            models("SELECT AGG(sum_sal) AS sum_sal\n  FROM scott_model"),
            ["scott_model"]
        );
    }
}
