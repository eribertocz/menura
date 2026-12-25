//! Grouping sets of a SQL-form query (SQG-2) and its grouping items (SQG-3), shared by the
//! query tree, the bound query and the plan of each grouping set (SQG-1.2, SQG-5.1).

use menura_model::expression::{Expression, Identifier, IntegerLiteral, Literal, Reference};

use crate::origin::QueryLocation;

/// The most grouping sets a query may have (SQG-2.4).
pub const MAXIMUM_GROUPING_SETS: usize = 64;

/// The most arguments of one `GROUPING (…)` call (SQG-3.1).
pub const MAXIMUM_GROUPING_ARGUMENTS: usize = 31;

/// One grouping set (SQG-2.3): the output positions of its keys, and how the query writes them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupingSet {
    keys: Vec<usize>,
    written: String,
}

impl GroupingSet {
    /// The set of the keys at output positions `keys`, from 0, written `written` (such as
    /// `(region, year)`, or `()` for the empty set). Each position counts once (SQG-2.2).
    ///
    /// ```
    /// use menura_representations::grouping::GroupingSet;
    /// let set = GroupingSet::new(vec![2, 0, 2], "(c, a)".to_owned());
    /// assert_eq!(set.keys(), &[0, 2]);
    /// assert!(set.has_key(2) && !set.has_key(1));
    /// ```
    #[must_use]
    pub fn new(mut keys: Vec<usize>, written: String) -> Self {
        keys.sort_unstable();
        keys.dedup();
        Self { keys, written }
    }

    /// The output positions of its keys, ascending, each once.
    #[must_use]
    pub fn keys(&self) -> &[usize] {
        &self.keys
    }

    /// Whether the output at `position` is a key of the set.
    #[must_use]
    pub fn has_key(&self, position: usize) -> bool {
        self.keys.binary_search(&position).is_ok()
    }

    /// The set as the query writes its keys, such as `(region, year)` (SQG-4.2).
    #[must_use]
    pub fn written(&self) -> &str {
        &self.written
    }
}

/// The grouping sets of a query, in their order (SQG-2.3): at least one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupingSets {
    sets: Vec<GroupingSet>,
    extension_origin: Option<QueryLocation>,
}

impl GroupingSets {
    /// The sets `sets` of a SQL-form `GROUP BY`, in order; `None` when there is none.
    #[must_use]
    pub fn new(sets: Vec<GroupingSet>) -> Option<Self> {
        (!sets.is_empty()).then_some(Self {
            sets,
            extension_origin: None,
        })
    }

    /// The sets `sets` of the wide-table extension `grouping_sets` written at `origin`, in
    /// order (SQG-9.1); `None` when there is none.
    #[must_use]
    pub fn of_extension(sets: Vec<GroupingSet>, origin: QueryLocation) -> Option<Self> {
        (!sets.is_empty()).then_some(Self {
            sets,
            extension_origin: Some(origin),
        })
    }

    /// Wide-table form: where the extension `grouping_sets` is written (SQG-9.7); `None` for
    /// the sets of a SQL-form `GROUP BY`.
    #[must_use]
    pub fn extension_origin(&self) -> Option<&QueryLocation> {
        self.extension_origin.as_ref()
    }

    /// The sets, in order.
    #[must_use]
    pub fn sets(&self) -> &[GroupingSet] {
        &self.sets
    }

    /// Whether the output at `position` is absent from at least one set, and so is NULL in
    /// some rows (SQG-6.1).
    #[must_use]
    pub fn is_sometimes_absent(&self, position: usize) -> bool {
        self.sets.iter().any(|set| !set.has_key(position))
    }
}

/// A grouping item (SQG-3.2): a scalar expression over `GROUPING (…)` terms and literals.
///
/// Its expression holds each `GROUPING (…)` term as a placeholder reference that
/// [`GroupingItem::placeholder`] writes; `calls` holds the arguments of each term, as output
/// positions, in the order of the placeholders' indexes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupingItem {
    expression: Expression,
    calls: Vec<Vec<usize>>,
}

/// The text before the index in the name of a placeholder.
const PLACEHOLDER_PREFIX: &str = "#";

impl GroupingItem {
    /// The item whose expression is `expression`, each `GROUPING (…)` term written as
    /// [`GroupingItem::placeholder`] of its index in `calls`, which holds the output positions
    /// of each term's arguments, in order.
    #[must_use]
    pub fn new(expression: Expression, calls: Vec<Vec<usize>>) -> Self {
        Self { expression, calls }
    }

    /// The item that is one `GROUPING (…)` term alone over the output positions `arguments`,
    /// in order: the grouping output of the wide-table form (SQG-9.3).
    ///
    /// ```
    /// use menura_representations::grouping::GroupingItem;
    /// let item = GroupingItem::lone_term(vec![0, 1]).unwrap();
    /// assert!(item.is_lone_term());
    /// assert_eq!(item.calls(), &[vec![0, 1]]);
    /// ```
    #[must_use]
    pub fn lone_term(arguments: Vec<usize>) -> Option<Self> {
        Self::placeholder(0).map(|expression| Self::new(expression, vec![arguments]))
    }

    /// The name of the placeholder of the `GROUPING (…)` term at `index`: a delimited name.
    #[must_use]
    pub fn placeholder_name(index: usize) -> String {
        format!("{PLACEHOLDER_PREFIX}{index}")
    }

    /// The placeholder of the `GROUPING (…)` term at `index`.
    #[must_use]
    pub fn placeholder(index: usize) -> Option<Expression> {
        Identifier::delimited(&Self::placeholder_name(index)).map(|name| {
            Expression::Reference(Reference {
                qualifier: None,
                name,
            })
        })
    }

    /// The index of the `GROUPING (…)` term `reference` stands for, when it is a placeholder.
    #[must_use]
    pub fn placeholder_index(reference: &Reference) -> Option<usize> {
        if reference.qualifier.is_some() || !reference.name.is_delimited() {
            return None;
        }
        reference
            .name
            .text()
            .strip_prefix(PLACEHOLDER_PREFIX)?
            .parse()
            .ok()
    }

    /// The expression, with its placeholders.
    #[must_use]
    pub fn expression(&self) -> &Expression {
        &self.expression
    }

    /// The arguments of each `GROUPING (…)` term, as output positions.
    #[must_use]
    pub fn calls(&self) -> &[Vec<usize>] {
        &self.calls
    }

    /// Whether the item is one `GROUPING (…)` term alone, never NULL (SQG-6.1).
    #[must_use]
    pub fn is_lone_term(&self) -> bool {
        matches!(&self.expression, Expression::Reference(reference)
            if Self::placeholder_index(reference).is_some())
    }

    /// The value of `GROUPING (k1, …, kn)` with arguments `arguments` in a row of `set`: bit
    /// n − i is set when ki is not a key of `set` (SQG-3.1).
    ///
    /// ```
    /// use menura_representations::grouping::{GroupingItem, GroupingSet};
    /// let set = GroupingSet::new(vec![0], "(a)".to_owned());
    /// assert_eq!(GroupingItem::term_value(&[0, 1], &set), 1);
    /// assert_eq!(GroupingItem::term_value(&[1, 0], &set), 2);
    /// ```
    #[must_use]
    pub fn term_value(arguments: &[usize], set: &GroupingSet) -> u32 {
        arguments.iter().fold(0, |value, argument| {
            (value << 1) | u32::from(!set.has_key(*argument))
        })
    }

    /// The expression of the item in a row of `set`: each `GROUPING (…)` term replaced by its
    /// integer value for `set` (SQG-1.2). With every key present, each term is 0 (SQG-3.3).
    #[must_use]
    pub fn value(&self, set: &GroupingSet) -> Expression {
        let mut expression = self.expression.clone();
        let calls = &self.calls;
        replace_placeholders(&mut expression, &|index| {
            calls
                .get(index)
                .and_then(|arguments| integer(Self::term_value(arguments, set)))
        });
        expression
    }
}

/// The integer literal `value`.
fn integer(value: u32) -> Option<Expression> {
    IntegerLiteral::new(&value.to_string())
        .map(|literal| Expression::Literal(Literal::Integer(literal)))
}

/// Replaces in `expression` each placeholder whose index `replacement` maps to an expression.
fn replace_placeholders(
    expression: &mut Expression,
    replacement: &dyn Fn(usize) -> Option<Expression>,
) {
    let mut pending = vec![expression];
    while let Some(node) = pending.pop() {
        if let Expression::Reference(reference) = node
            && let Some(value) = GroupingItem::placeholder_index(reference).and_then(replacement)
        {
            *node = value;
            continue;
        }
        pending.extend(children_mut(node));
    }
}

/// The direct subexpressions of `expression` that a grouping item may hold (SQG-3.2).
fn children_mut(expression: &mut Expression) -> Vec<&mut Expression> {
    match expression {
        Expression::Unary { operand, .. }
        | Expression::IsNull { operand, .. }
        | Expression::Cast { operand, .. }
        | Expression::Extract { operand, .. }
        | Expression::DateTrunc { operand, .. } => vec![operand.as_mut()],
        Expression::Binary { left, right, .. } | Expression::IsDistinctFrom { left, right, .. } => {
            vec![left.as_mut(), right.as_mut()]
        }
        Expression::InList { operand, list, .. } => std::iter::once(operand.as_mut())
            .chain(list.iter_mut())
            .collect(),
        Expression::Between {
            operand, low, high, ..
        } => vec![operand.as_mut(), low.as_mut(), high.as_mut()],
        Expression::Like {
            operand, pattern, ..
        } => vec![operand.as_mut(), pattern.as_mut()],
        Expression::Case {
            operand,
            branches,
            otherwise,
        } => operand
            .as_deref_mut()
            .into_iter()
            .chain(
                branches
                    .iter_mut()
                    .flat_map(|branch| [&mut branch.condition, &mut branch.result]),
            )
            .chain(otherwise.as_deref_mut())
            .collect(),
        Expression::DateAdd {
            amount, operand, ..
        } => vec![amount.as_mut(), operand.as_mut()],
        Expression::DateDiff { start, end, .. } => vec![start.as_mut(), end.as_mut()],
        Expression::Function { arguments, .. } => arguments.iter_mut().collect(),
        Expression::Literal(_)
        | Expression::Reference(_)
        | Expression::MetricAggregate(_)
        | Expression::UserAttribute(_)
        | Expression::CurrentDate
        | Expression::CurrentTime
        | Expression::CurrentTimestamp
        | Expression::Aggregate { .. } => Vec::new(),
    }
}

#[cfg(test)]
mod tests;
