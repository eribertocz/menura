//! The text of one `SELECT` and of the whole statement, in the fixed format of E6-4.9:
//! keywords in upper case, one clause per line, two-space indentation, no trailing spaces.
//! The dialect writes each column item and the lines that end the statement.

use crate::dialect::Dialect;

/// One select item, kept structured until the statement is printed, so that no dialect reads
/// SQL text back (E6-7.1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum SelectItem {
    /// The column `column` of the relation `relation` of the `FROM`, read under its own name:
    /// both are quoted identifiers.
    Column {
        /// The quoted name of the relation.
        relation: String,
        /// The quoted name of the column.
        column: String,
    },
    /// Any other item, written as it is.
    Text(String),
}

impl SelectItem {
    /// The column `column` of the relation `relation`, both quoted identifiers.
    pub(crate) fn column(relation: &str, column: &str) -> Self {
        Self::Column {
            relation: relation.to_owned(),
            column: column.to_owned(),
        }
    }

    /// The text of the item as `dialect` writes it.
    fn written(&self, dialect: &dyn Dialect) -> String {
        match self {
            Self::Column { relation, column } => dialect.select_column(relation, column),
            Self::Text(text) => text.clone(),
        }
    }
}

impl From<String> for SelectItem {
    fn from(text: String) -> Self {
        Self::Text(text)
    }
}

/// `items` as select items written as they are.
pub(crate) fn text_items(items: Vec<String>) -> Vec<SelectItem> {
    items.into_iter().map(SelectItem::Text).collect()
}

/// One `SELECT`: its items, its `FROM` and its further clauses, in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SelectBody {
    /// The select items, in order.
    pub(crate) items: Vec<SelectItem>,
    /// The text after `FROM`.
    pub(crate) from: String,
    /// The clauses after `FROM`, in order, each on its own line (`WHERE …`, `LIMIT …`).
    pub(crate) clauses: Vec<String>,
}

pub(crate) const INDENT: &str = "  ";

impl SelectBody {
    /// The lines of the body, indented by `depth` levels, each item as `dialect` writes it.
    fn lines(&self, depth: usize, dialect: &dyn Dialect) -> Vec<String> {
        let indent = INDENT.repeat(depth);
        let mut lines = vec![format!("{indent}SELECT")];
        let last = self.items.len().saturating_sub(1);
        for (index, item) in self.items.iter().enumerate() {
            let separator = if index == last { "" } else { "," };
            let item = item.written(dialect);
            lines.push(format!("{indent}{INDENT}{item}{separator}"));
        }
        match self.from.rsplit_once('\n') {
            Some((text, closing)) => {
                lines.push(format!("{indent}FROM {text}"));
                lines.push(format!("{indent}{closing}"));
            }
            None => lines.push(format!("{indent}FROM {}", self.from)),
        }
        for clause in &self.clauses {
            lines.push(format!("{indent}{clause}"));
        }
        lines
    }
}

/// `first`, then `UNION ALL` and each of `others`, one clause per line (E6-4.9).
pub(crate) fn union_all(
    dialect: &dyn Dialect,
    first: SelectBody,
    others: &[SelectBody],
) -> SelectBody {
    let mut body = first;
    for other in others {
        body.clauses.push("UNION ALL".to_owned());
        body.clauses.extend(other.lines(0, dialect));
    }
    body
}

/// `first`, then the line `operator` and `second`, one clause per line (E6-4.9).
pub(crate) fn combined(
    dialect: &dyn Dialect,
    first: SelectBody,
    operator: String,
    second: &SelectBody,
) -> SelectBody {
    let mut body = first;
    body.clauses.push(operator);
    body.clauses.extend(second.lines(0, dialect));
    body
}

/// The statement `WITH` every named body, in order, then the final `SELECT` (E6-4.1, E6-4.4),
/// then the lines `dialect` ends every statement with (E6-7.8).
pub(crate) fn statement(
    dialect: &dyn Dialect,
    steps: &[(String, SelectBody)],
    last: &SelectBody,
) -> String {
    let mut lines = vec!["WITH".to_owned()];
    let count = steps.len();
    for (index, (name, body)) in steps.iter().enumerate() {
        lines.push(format!("{INDENT}{name} AS ("));
        lines.extend(body.lines(2, dialect));
        let separator = if index.saturating_add(1) == count {
            ""
        } else {
            ","
        };
        lines.push(format!("{INDENT}){separator}"));
    }
    lines.extend(last.lines(0, dialect));
    lines.extend(dialect.statement_end());
    lines.join("\n")
}
