//! Grouping sets of a SQL-form query (SQG-2) and its grouping items (SQG-3), shared by the
//! query tree, the bound query and the plan of each grouping set (SQG-1.2, SQG-5.1).

use menura_model::expression::{Expression, Identifier, IntegerLiteral, Literal, Reference};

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
}

impl GroupingSets {
    /// The sets `sets`, in order; `None` when there is none.
    #[must_use]
    pub fn new(sets: Vec<GroupingSet>) -> Option<Self> {
        (!sets.is_empty()).then_some(Self { sets })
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
mod tests {
    use menura_model::expression::{
        BinaryOperator, CaseBranch, CastTarget, DateUnit, ExtractPart, LikeCase, ScalarFunction,
        UnaryOperator,
    };

    use super::*;

    fn set(keys: &[usize]) -> GroupingSet {
        GroupingSet::new(keys.to_vec(), String::new())
    }

    #[test]
    fn sqg_3_1_grouping_bits_follow_argument_order() {
        let finest = set(&[0, 1]);
        let coarser = set(&[0]);
        let total = set(&[]);
        assert_eq!(GroupingItem::term_value(&[0, 1], &finest), 0);
        assert_eq!(GroupingItem::term_value(&[0, 1], &coarser), 1);
        assert_eq!(GroupingItem::term_value(&[0, 1], &total), 3);
        assert_eq!(GroupingItem::term_value(&[1, 0], &coarser), 2);
    }

    #[test]
    fn sqg_3_3_grouping_is_zero_when_every_key_is_present() {
        let Some(placeholder) = GroupingItem::placeholder(0) else {
            panic!("a placeholder");
        };
        let item = GroupingItem::new(placeholder, vec![vec![0]]);
        assert!(item.is_lone_term());
        assert_eq!(item.value(&set(&[0])), integer(0).unwrap());
        assert_eq!(item.value(&set(&[])), integer(1).unwrap());
    }

    /// An expression with a leaf of `leaf` at every child position a grouping item may hold:
    /// each leaf is `leaf(0)` or `leaf(1)`.
    fn every_node(leaf: &dyn Fn(usize) -> Expression) -> Expression {
        let mut arguments = predicate_nodes(leaf);
        arguments.extend(other_nodes(leaf));
        Expression::Function {
            function: ScalarFunction::Year,
            arguments,
        }
    }

    /// The operator and predicate nodes of [`every_node`].
    fn predicate_nodes(leaf: &dyn Fn(usize) -> Expression) -> Vec<Expression> {
        let boxed = |index| Box::new(leaf(index));
        vec![
            Expression::Unary {
                operator: UnaryOperator::Minus,
                operand: boxed(0),
            },
            Expression::Binary {
                operator: BinaryOperator::Add,
                left: boxed(0),
                right: boxed(1),
            },
            Expression::IsNull {
                operand: boxed(1),
                negated: false,
            },
            Expression::IsDistinctFrom {
                left: boxed(0),
                right: boxed(1),
                negated: true,
            },
            Expression::InList {
                operand: boxed(0),
                list: vec![leaf(1), leaf(0)],
                negated: false,
            },
            Expression::Between {
                operand: boxed(1),
                low: boxed(0),
                high: boxed(1),
                negated: false,
            },
            Expression::Like {
                operand: boxed(0),
                pattern: boxed(1),
                case: LikeCase::Sensitive,
                negated: false,
            },
        ]
    }

    /// The `CASE`, `CAST`, date and leaf nodes of [`every_node`].
    fn other_nodes(leaf: &dyn Fn(usize) -> Expression) -> Vec<Expression> {
        let boxed = |index| Box::new(leaf(index));
        vec![
            Expression::Case {
                operand: Some(boxed(0)),
                branches: vec![CaseBranch {
                    condition: leaf(1),
                    result: leaf(0),
                }],
                otherwise: Some(boxed(1)),
            },
            Expression::Cast {
                operand: boxed(0),
                target: CastTarget::Text,
            },
            Expression::Extract {
                part: ExtractPart::Year,
                operand: boxed(1),
            },
            Expression::DateTrunc {
                unit: DateUnit::Year,
                operand: boxed(0),
            },
            Expression::DateAdd {
                unit: DateUnit::Year,
                amount: boxed(1),
                operand: boxed(0),
            },
            Expression::DateDiff {
                unit: DateUnit::Year,
                start: boxed(0),
                end: boxed(1),
            },
            Expression::CurrentDate,
        ]
    }

    #[test]
    fn sqg_1_2_every_grouping_term_is_replaced_by_its_value() {
        let item = GroupingItem::new(
            every_node(&|index| GroupingItem::placeholder(index).unwrap()),
            vec![vec![0, 1], vec![1]],
        );
        assert!(!item.is_lone_term());
        for (keys, first, second) in [(&[0, 1][..], 0, 0), (&[0][..], 1, 1), (&[][..], 3, 1)] {
            let values = [first, second];
            let expected = every_node(&|index| integer(values[index]).unwrap());
            assert_eq!(item.value(&set(keys)), expected, "{keys:?}");
        }
    }

    #[test]
    fn sqg_3_1_placeholders_name_their_term() {
        let placeholder = GroupingItem::placeholder(7).unwrap();
        let Expression::Reference(reference) = &placeholder else {
            panic!("a reference");
        };
        assert_eq!(GroupingItem::placeholder_index(reference), Some(7));
        assert_eq!(GroupingItem::placeholder_name(7), "#7");
        let item = GroupingItem::new(placeholder.clone(), vec![vec![2]]);
        assert_eq!(item.expression(), &placeholder);
        assert_eq!(item.calls(), &[vec![2]]);
        let references = [
            (None, Identifier::regular("region")),
            (Identifier::regular("s"), Identifier::delimited("#1")),
            (None, Identifier::delimited("#x")),
            (None, Identifier::delimited("y")),
        ];
        for (qualifier, name) in references {
            let other = Reference {
                qualifier,
                name: name.unwrap(),
            };
            assert_eq!(GroupingItem::placeholder_index(&other), None, "{other:?}");
        }
    }

    #[test]
    fn sqg_2_2_a_set_keeps_each_key_once_and_its_written_form() {
        let set = GroupingSet::new(vec![2, 0, 2], "(c, a)".to_owned());
        assert_eq!(set.keys(), &[0, 2]);
        assert!(set.has_key(2) && !set.has_key(1));
        assert_eq!(set.written(), "(c, a)");
        let sets = GroupingSets::new(vec![set.clone()]).unwrap();
        assert_eq!(sets.sets(), &[set]);
    }

    #[test]
    fn sqg_6_1_absent_keys_are_known() {
        let sets = GroupingSets::new(vec![set(&[0, 1]), set(&[0])]).unwrap();
        assert!(!sets.is_sometimes_absent(0));
        assert!(sets.is_sometimes_absent(1));
        assert!(GroupingSets::new(Vec::new()).is_none());
    }
}
