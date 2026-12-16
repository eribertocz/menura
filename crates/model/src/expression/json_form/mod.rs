//! The JSON form of a normalized tree (E0H-3.4): the document every hash of a tree covers.
//!
//! Each node is an object with a `node` member naming its kind; operands and arguments keep
//! their order (E0H-1.4). Names are written normalized (E0D-1.1), so a regular identifier and
//! the delimited identifier of its normalized text have the same form (E0H-1.3). Literals keep
//! their value and their type as written (`1.50` has scale 2); nothing is rewritten.

mod literal;
mod words;

use super::call::{AggregateCall, DateUnit, ScalarFunction};
use super::cast::CastTarget;
use super::name::{Identifier, Reference};
use super::operator::{BinaryOperator, LikeCase, UnaryOperator};
use super::tree::{CaseBranch, Expression};
use crate::json::JsonForm;

impl Expression {
    /// The JSON form of the tree (E0H-3.4).
    ///
    /// Each kind of node is written by a function of its own, so that each level of a nested
    /// tree takes little stack (E0F-2.2).
    ///
    /// ```
    /// use menura_model::expression::{Expression, Identifier, Reference};
    ///
    /// let regular = Expression::Reference(Reference {
    ///     qualifier: None,
    ///     name: Identifier::regular("amount").unwrap(),
    /// });
    /// let delimited = Expression::Reference(Reference {
    ///     qualifier: None,
    ///     name: Identifier::delimited("AMOUNT").unwrap(),
    /// });
    /// assert_eq!(regular.json_form(), delimited.json_form());
    /// ```
    #[must_use]
    pub fn json_form(&self) -> JsonForm {
        match self {
            Self::Unary { operator, operand } => unary(*operator, operand),
            Self::Binary {
                operator,
                left,
                right,
            } => binary(*operator, left, right),
            Self::IsNull { operand, negated } => is_null(operand, *negated),
            Self::IsDistinctFrom {
                left,
                right,
                negated,
            } => is_distinct_from(left, right, *negated),
            Self::InList {
                operand,
                list,
                negated,
            } => in_list(operand, list, *negated),
            Self::Between {
                operand,
                low,
                high,
                negated,
            } => between(operand, [low, high], *negated),
            Self::Like {
                operand,
                pattern,
                case,
                negated,
            } => like(operand, pattern, *case, *negated),
            Self::Case {
                operand,
                branches,
                otherwise,
            } => case(operand.as_deref(), branches, otherwise.as_deref()),
            _ => self.call_form(),
        }
    }

    /// The form of casts, date functions, scalar functions and aggregates.
    fn call_form(&self) -> JsonForm {
        match self {
            Self::Cast { operand, target } => cast(operand, *target),
            Self::Extract { part, operand } => {
                unit_call("extract", "part", words::extract_part(*part), operand)
            }
            Self::DateTrunc { unit, operand } => {
                unit_call("date_trunc", "unit", words::date_unit(*unit), operand)
            }
            Self::DateAdd {
                unit,
                amount,
                operand,
            } => date_add(*unit, amount, operand),
            Self::DateDiff { unit, start, end } => date_diff(*unit, start, end),
            Self::Function {
                function,
                arguments,
            } => function_call(*function, arguments),
            Self::Aggregate { call, filter } => aggregate(call, filter.as_deref()),
            _ => self.leaf_form(),
        }
    }

    /// The form of a node without parts.
    fn leaf_form(&self) -> JsonForm {
        match self {
            Self::Literal(value) => literal::literal(value),
            Self::Reference(reference) => node("reference", [("name", reference.json_form())]),
            Self::MetricAggregate(reference) => {
                node("metric_aggregate", [("metric", reference.json_form())])
            }
            Self::UserAttribute(name) => node("user_attribute", [("name", JsonForm::text(name))]),
            Self::CurrentDate => node("current_date", []),
            Self::CurrentTime => node("current_time", []),
            Self::CurrentTimestamp => node("current_timestamp", []),
            _ => JsonForm::Null,
        }
    }
}

fn unary(operator: UnaryOperator, operand: &Expression) -> JsonForm {
    let operand = operand.json_form();
    node(
        "unary",
        [
            ("operator", JsonForm::text(words::unary(operator))),
            ("operand", operand),
        ],
    )
}

fn binary(operator: BinaryOperator, left: &Expression, right: &Expression) -> JsonForm {
    let left = left.json_form();
    let right = right.json_form();
    node(
        "binary",
        [
            ("operator", JsonForm::text(words::binary(operator))),
            ("left", left),
            ("right", right),
        ],
    )
}

fn is_null(operand: &Expression, negated: bool) -> JsonForm {
    let operand = operand.json_form();
    node(
        "is_null",
        [("operand", operand), ("negated", flag(negated))],
    )
}

fn is_distinct_from(left: &Expression, right: &Expression, negated: bool) -> JsonForm {
    let left = left.json_form();
    let right = right.json_form();
    node(
        "is_distinct_from",
        [("left", left), ("right", right), ("negated", flag(negated))],
    )
}

fn in_list(operand: &Expression, list: &[Expression], negated: bool) -> JsonForm {
    let operand = operand.json_form();
    let list = trees(list);
    node(
        "in_list",
        [
            ("operand", operand),
            ("list", list),
            ("negated", flag(negated)),
        ],
    )
}

fn between(operand: &Expression, [low, high]: [&Expression; 2], negated: bool) -> JsonForm {
    let operand = operand.json_form();
    let low = low.json_form();
    let high = high.json_form();
    node(
        "between",
        [
            ("operand", operand),
            ("low", low),
            ("high", high),
            ("negated", flag(negated)),
        ],
    )
}

fn like(operand: &Expression, pattern: &Expression, case: LikeCase, negated: bool) -> JsonForm {
    let operand = operand.json_form();
    let pattern = pattern.json_form();
    node(
        words::like_case(case),
        [
            ("operand", operand),
            ("pattern", pattern),
            ("negated", flag(negated)),
        ],
    )
}

fn case(
    operand: Option<&Expression>,
    branches: &[CaseBranch],
    otherwise: Option<&Expression>,
) -> JsonForm {
    let operand = optional_tree(operand);
    let branches = JsonForm::list(branches, CaseBranch::json_form);
    let otherwise = optional_tree(otherwise);
    node(
        "case",
        [
            ("operand", operand),
            ("branches", branches),
            ("otherwise", otherwise),
        ],
    )
}

fn cast(operand: &Expression, target: CastTarget) -> JsonForm {
    let operand = operand.json_form();
    node(
        "cast",
        [("operand", operand), ("target", cast_target(target))],
    )
}

/// `EXTRACT` or `DATE_TRUNC`: the node `kind` with its `member` word, then `operand`.
fn unit_call(kind: &str, member: &str, word: &str, operand: &Expression) -> JsonForm {
    let operand = operand.json_form();
    node(kind, [(member, JsonForm::text(word)), ("operand", operand)])
}

fn date_add(unit: DateUnit, amount: &Expression, operand: &Expression) -> JsonForm {
    let amount = amount.json_form();
    let operand = operand.json_form();
    node(
        "date_add",
        [
            ("unit", JsonForm::text(words::date_unit(unit))),
            ("amount", amount),
            ("operand", operand),
        ],
    )
}

fn date_diff(unit: DateUnit, start: &Expression, end: &Expression) -> JsonForm {
    let start = start.json_form();
    let end = end.json_form();
    node(
        "date_diff",
        [
            ("unit", JsonForm::text(words::date_unit(unit))),
            ("start", start),
            ("end", end),
        ],
    )
}

fn function_call(function: ScalarFunction, arguments: &[Expression]) -> JsonForm {
    let arguments = trees(arguments);
    node(
        "function",
        [
            ("function", JsonForm::text(words::scalar_function(function))),
            ("arguments", arguments),
        ],
    )
}

fn aggregate(call: &AggregateCall, filter: Option<&Expression>) -> JsonForm {
    let call = call.json_form();
    let filter = optional_tree(filter);
    node("aggregate", [("call", call), ("filter", filter)])
}

impl AggregateCall {
    /// The JSON form of the call (E0H-3.4), without its `FILTER`.
    #[must_use]
    pub fn json_form(&self) -> JsonForm {
        match self {
            Self::CountRows => JsonForm::object([("function", JsonForm::text("count_rows"))]),
            Self::Simple { function, argument } => JsonForm::object([
                (
                    "function",
                    JsonForm::text(words::simple_aggregate(*function)),
                ),
                ("argument", argument.json_form()),
            ]),
            Self::Distinct { function, argument } => JsonForm::object([
                (
                    "function",
                    JsonForm::text(words::distinct_aggregate(*function)),
                ),
                ("distinct", JsonForm::Boolean(true)),
                ("argument", argument.json_form()),
            ]),
            Self::Percentile {
                function,
                fraction,
                ordering,
                direction,
            } => JsonForm::object([
                ("function", JsonForm::text(words::percentile(*function))),
                ("fraction", fraction.json_form()),
                ("ordering", ordering.json_form()),
                ("direction", JsonForm::text(words::direction(*direction))),
            ]),
        }
    }
}

impl CaseBranch {
    /// The JSON form of the branch (E0H-3.4).
    #[must_use]
    pub fn json_form(&self) -> JsonForm {
        JsonForm::object([
            ("when", self.condition.json_form()),
            ("then", self.result.json_form()),
        ])
    }
}

impl Reference {
    /// The JSON form of the reference: `{"qualifier": …, "name": …}` with normalized names
    /// (E0H-1.3); `qualifier` is `null` when none is written.
    #[must_use]
    pub fn json_form(&self) -> JsonForm {
        JsonForm::object([
            (
                "qualifier",
                JsonForm::optional(
                    self.qualifier
                        .as_ref()
                        .map(|qualifier| JsonForm::Text(qualifier.normalized())),
                ),
            ),
            ("name", JsonForm::Text(self.name.normalized())),
        ])
    }
}

impl Identifier {
    /// The normalized name the identifier refers to (E0D-1.1): a regular identifier in upper
    /// case, a delimited one exactly as written without its quotes.
    ///
    /// ```
    /// use menura_model::expression::Identifier;
    /// assert_eq!(Identifier::regular("amount").unwrap().normalized(), "AMOUNT");
    /// assert_eq!(Identifier::delimited("amount").unwrap().normalized(), "amount");
    /// ```
    #[must_use]
    pub fn normalized(&self) -> String {
        if self.is_delimited() {
            self.text().to_owned()
        } else {
            menura_contracts::normalize_unquoted_identifier(self.text())
        }
    }
}

/// A node object: `{"node": kind, …members}`.
fn node<const COUNT: usize>(kind: &str, members: [(&str, JsonForm); COUNT]) -> JsonForm {
    let mut object = JsonForm::object(members);
    if let JsonForm::Object(entries) = &mut object {
        entries.insert("node".to_owned(), JsonForm::text(kind));
    }
    object
}

fn flag(value: bool) -> JsonForm {
    JsonForm::Boolean(value)
}

fn trees(expressions: &[Expression]) -> JsonForm {
    JsonForm::list(expressions, Expression::json_form)
}

fn optional_tree(expression: Option<&Expression>) -> JsonForm {
    JsonForm::optional(expression.map(Expression::json_form))
}

fn cast_target(target: CastTarget) -> JsonForm {
    match target {
        CastTarget::Decimal(decimal) => JsonForm::object([
            ("type", JsonForm::text(words::cast_target(target))),
            (
                "precision",
                JsonForm::Integer(i64::from(decimal.precision())),
            ),
            ("scale", JsonForm::Integer(i64::from(decimal.scale()))),
        ]),
        _ => JsonForm::object([("type", JsonForm::text(words::cast_target(target)))]),
    }
}
