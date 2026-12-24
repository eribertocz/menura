//! The text of one `SELECT` and of the whole statement, in the fixed format of E6-4.9:
//! keywords in upper case, one clause per line, two-space indentation, no trailing spaces.
//! The dialect writes each select item and the lines that end the statement.

use crate::dialect::Dialect;

/// One `SELECT`: its items, its `FROM` and its further clauses, in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SelectBody {
    /// The select items, in order.
    pub(crate) items: Vec<String>,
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
            let item = dialect.select_item(item);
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
        let separator = if index + 1 == count { "" } else { "," };
        lines.push(format!("{INDENT}){separator}"));
    }
    lines.extend(last.lines(0, dialect));
    lines.extend(dialect.statement_end());
    lines.join("\n")
}
