//! The parameters each side of each comparison of a query-filter predicate binds, recorded
//! while the predicate is written, so that the compiled plan can point its filter terms at
//! their parameters (PLN-9.3) without reading the generated SQL.

use std::collections::BTreeMap;

use menura_model::expression::{BinaryOperator, Expression};
use menura_representations::origin::QueryLocation;

/// What one side of a comparison binds.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SideBindings {
    /// The positions of the parameters the side's SQL reads, new or shared, in order of first
    /// appearance, without duplicates.
    pub positions: Vec<u64>,
    /// Whether the side contains a literal written in the SQL (E6-4.11).
    pub inlined: bool,
}

/// What each side of one comparison binds. The sides are, in order: `left` and `right` of
/// `=`, `<>`, `<`, `<=`, `>` and `>=`; the tested value and the list of `IN`; the tested
/// value and both bounds of `BETWEEN`; the tested value and the pattern of `LIKE` and
/// `ILIKE`; the tested value of `IS NULL`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ComparisonBindings {
    /// One entry per side.
    pub sides: Vec<SideBindings>,
}

/// The bindings of the comparisons of the predicate of one `Filter` node of query origin.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilterBindings {
    /// The query element the node comes from.
    pub origin: QueryLocation,
    /// One entry per comparison of the predicate, in pre-order: each comparison before the
    /// comparisons inside it, operands in written order. A comparison the SQL does not write
    /// binds nothing.
    pub comparisons: Vec<ComparisonBindings>,
}

/// The address of an expression of the predicate being written, which identifies it.
type Address = usize;

/// A comparison being written, and the side being written, if any.
#[derive(Debug)]
struct Frame {
    comparison: usize,
    side: Option<usize>,
}

/// The predicate being written.
#[derive(Debug)]
struct OpenTrace {
    origin: QueryLocation,
    /// The index of each comparison of the predicate, by address.
    comparisons: BTreeMap<Address, usize>,
    /// The comparison and side of each operand of a comparison side, by address.
    sides: BTreeMap<Address, (usize, usize)>,
    bindings: Vec<ComparisonBindings>,
    frames: Vec<Frame>,
}

/// The recorder of the bindings of the query-filter predicates of a statement.
#[derive(Debug, Default)]
pub(crate) struct ComparisonTrace {
    open: Option<OpenTrace>,
    finished: Vec<FilterBindings>,
}

impl ComparisonTrace {
    /// Starts recording the comparisons of `predicate`, which comes from `origin`.
    pub(crate) fn start(&mut self, origin: &QueryLocation, predicate: &Expression) {
        let mut open = OpenTrace {
            origin: origin.clone(),
            comparisons: BTreeMap::new(),
            sides: BTreeMap::new(),
            bindings: Vec::new(),
            frames: Vec::new(),
        };
        let mut pending = vec![predicate];
        while let Some(expression) = pending.pop() {
            if let Some(sides) = comparison_sides(expression) {
                let index = open.bindings.len();
                open.comparisons.insert(address(expression), index);
                for (side, operands) in sides.iter().enumerate() {
                    for operand in operands {
                        open.sides.insert(address(operand), (index, side));
                    }
                }
                open.bindings.push(ComparisonBindings {
                    sides: vec![SideBindings::default(); sides.len()],
                });
            }
            pending.extend(operands(expression).into_iter().rev());
        }
        self.open = Some(open);
    }

    /// Ends the recording started by [`ComparisonTrace::start`].
    pub(crate) fn finish(&mut self) {
        if let Some(open) = self.open.take() {
            self.finished.push(FilterBindings {
                origin: open.origin,
                comparisons: open.bindings,
            });
        }
    }

    /// Notes that `expression` is being written: it becomes the side being written of the
    /// innermost comparison it is an operand of, and, when it is a comparison, the innermost
    /// comparison. Returns whether it is a comparison, to pass to [`ComparisonTrace::leave`].
    pub(crate) fn enter(&mut self, expression: &Expression) -> bool {
        let Some(open) = self.open.as_mut() else {
            return false;
        };
        let address = address(expression);
        if let (Some(frame), Some((comparison, side))) =
            (open.frames.last_mut(), open.sides.get(&address))
            && frame.comparison == *comparison
        {
            frame.side = Some(*side);
        }
        let found = open.comparisons.get(&address).copied();
        if let Some(comparison) = found {
            open.frames.push(Frame {
                comparison,
                side: None,
            });
        }
        found.is_some()
    }

    /// Notes that the expression whose [`ComparisonTrace::enter`] returned `comparison` is
    /// written.
    pub(crate) fn leave(&mut self, comparison: bool) {
        if let (true, Some(open)) = (comparison, self.open.as_mut()) {
            open.frames.pop();
        }
    }

    /// Notes that the SQL reads the parameter at `position`.
    pub(crate) fn note_position(&mut self, position: u64) {
        self.note(|side| {
            if !side.positions.contains(&position) {
                side.positions.push(position);
            }
        });
    }

    /// Notes that the SQL writes a literal (E6-4.11).
    pub(crate) fn note_inlined(&mut self) {
        self.note(|side| side.inlined = true);
    }

    /// The recorded predicates, in the order written.
    pub(crate) fn take_finished(&mut self) -> Vec<FilterBindings> {
        std::mem::take(&mut self.finished)
    }

    /// Applies `action` to the side being written of every comparison being written.
    fn note(&mut self, mut action: impl FnMut(&mut SideBindings)) {
        let Some(open) = self.open.as_mut() else {
            return;
        };
        for frame in &open.frames {
            let side = frame.side.and_then(|side| {
                open.bindings
                    .get_mut(frame.comparison)
                    .and_then(|bindings| bindings.sides.get_mut(side))
            });
            if let Some(side) = side {
                action(side);
            }
        }
    }
}

fn address(expression: &Expression) -> Address {
    std::ptr::from_ref(expression).addr()
}

/// The operands of each side of `expression` when it is a comparison.
fn comparison_sides(expression: &Expression) -> Option<Vec<Vec<&Expression>>> {
    match expression {
        Expression::Binary {
            operator:
                BinaryOperator::Equal
                | BinaryOperator::NotEqual
                | BinaryOperator::Less
                | BinaryOperator::LessOrEqual
                | BinaryOperator::Greater
                | BinaryOperator::GreaterOrEqual,
            left,
            right,
        } => Some(vec![vec![left.as_ref()], vec![right.as_ref()]]),
        Expression::InList { operand, list, .. } => {
            Some(vec![vec![operand.as_ref()], list.iter().collect()])
        }
        Expression::Between {
            operand, low, high, ..
        } => Some(vec![
            vec![operand.as_ref()],
            vec![low.as_ref(), high.as_ref()],
        ]),
        Expression::Like {
            operand, pattern, ..
        } => Some(vec![vec![operand.as_ref()], vec![pattern.as_ref()]]),
        Expression::IsNull { operand, .. } => Some(vec![vec![operand.as_ref()]]),
        _ => None,
    }
}

/// The direct operands of `expression`, in written order.
fn operands(expression: &Expression) -> Vec<&Expression> {
    match expression {
        Expression::Literal(_)
        | Expression::Reference(_)
        | Expression::MetricAggregate(_)
        | Expression::UserAttribute(_)
        | Expression::CurrentDate
        | Expression::CurrentTime
        | Expression::CurrentTimestamp
        | Expression::Aggregate { .. } => Vec::new(),
        Expression::Unary { operand, .. }
        | Expression::IsNull { operand, .. }
        | Expression::Cast { operand, .. }
        | Expression::Extract { operand, .. }
        | Expression::DateTrunc { operand, .. } => vec![operand],
        Expression::Binary { left, right, .. } | Expression::IsDistinctFrom { left, right, .. } => {
            vec![left, right]
        }
        Expression::InList { operand, list, .. } => {
            std::iter::once(operand.as_ref()).chain(list).collect()
        }
        Expression::Between {
            operand, low, high, ..
        } => vec![operand, low, high],
        Expression::Like {
            operand, pattern, ..
        } => vec![operand, pattern],
        Expression::Case {
            operand,
            branches,
            otherwise,
        } => operand
            .as_deref()
            .into_iter()
            .chain(
                branches
                    .iter()
                    .flat_map(|branch| [&branch.condition, &branch.result]),
            )
            .chain(otherwise.as_deref())
            .collect(),
        Expression::DateAdd {
            amount, operand, ..
        } => vec![amount, operand],
        Expression::DateDiff { start, end, .. } => vec![start, end],
        Expression::Function { arguments, .. } => arguments.iter().collect(),
    }
}
