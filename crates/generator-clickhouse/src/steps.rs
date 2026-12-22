//! One common table expression per plan node, in plan order (E6-4.4).

use menura_contracts::types::query::{Direction, NullsOrder};
use menura_model::expression::Expression;
use std::collections::BTreeMap;

use menura_representations::logical_plan::{
    AggregateComponent, CarriedColumns, NamedExpression, Operation, OutputSchema, PlanNode,
    SortItem,
};
use menura_representations::names::ColumnPrefix;

use crate::body::SelectBody;
use crate::error::{GenerateError, InvariantViolation};
use crate::expression::{Columns, Environment, ExpressionWriter};
use crate::identifiers::quote;
use crate::join::JoinInputs;
use crate::ordering::sort_terms;
use crate::parameters::Parameters;
use crate::scan::ScanRole;
use crate::types::cast_sql;

/// A node already written: the name of its step and the `ORDER BY` its rows keep.
#[derive(Debug, Clone)]
pub(crate) struct WrittenNode {
    /// The quoted name of its common table expression.
    pub(crate) name: String,
    /// The `ORDER BY` clause of the nearest `Sort` below a `Limit`, restated wherever the
    /// order must hold, since SQL keeps no order between steps.
    pub(crate) ordering: Option<String>,
}

/// Writes the steps of one statement.
pub(crate) struct StepWriter<'input> {
    pub(crate) environment: &'input Environment<'input>,
    pub(crate) parameters: Parameters,
    pub(crate) steps: Vec<(String, SelectBody)>,
    /// The `right_prefix` of the `Join` whose right input is being written, for its `Scan`.
    pub(crate) column_prefix: Option<&'input ColumnPrefix>,
    /// Every node written so far, with its step, so that a node read twice is written once
    /// (E6-4.12).
    pub(crate) written: Vec<(&'input PlanNode, WrittenNode)>,
    /// The step of every node written so far, by the identity of the node: a node that
    /// several readers share, such as the visible rows of a dataset (E4-6.5c), is emitted once.
    pub(crate) emitted: BTreeMap<usize, WrittenNode>,
    /// The columns each step carries (E6-4.14); every column when it is empty.
    pub(crate) carried: CarriedColumns,
}

impl<'input> StepWriter<'input> {
    /// A writer with no step yet.
    pub(crate) fn new(environment: &'input Environment<'input>) -> Self {
        Self {
            environment,
            parameters: Parameters::default(),
            steps: Vec::new(),
            column_prefix: None,
            written: Vec::new(),
            emitted: BTreeMap::new(),
            carried: CarriedColumns::default(),
        }
    }

    /// A writer with no step yet whose steps carry only the columns read after them
    /// (E6-4.14), for the plan rooted at `plan`.
    pub(crate) fn pruning(environment: &'input Environment<'input>, plan: &PlanNode) -> Self {
        let mut writer = Self::new(environment);
        writer.carried = CarriedColumns::of(plan);
        writer
    }

    /// Writes the steps of `node`'s inputs, then the step of `node`; a node already written is
    /// not written again (E6-4.12).
    pub(crate) fn write(&mut self, node: &'input PlanNode) -> Result<WrittenNode, GenerateError> {
        let identity = std::ptr::from_ref(node).addr();
        if let Some(written) = self.emitted.get(&identity) {
            return Ok(written.clone());
        }
        let (body, ordering, kind) = self.step(node)?;
        let name = self.push_step(kind, body);
        let written = WrittenNode { name, ordering };
        self.written.push((node, written.clone()));
        self.emitted.insert(identity, written.clone());
        Ok(written)
    }

    /// The step of `node`, after the steps of its inputs: its body, the `ORDER BY` its rows
    /// keep, and its kind.
    fn step(
        &mut self,
        node: &'input PlanNode,
    ) -> Result<(SelectBody, Option<String>, &'static str), GenerateError> {
        let step = match node.operation() {
            Operation::Filter { input, predicate } => {
                (self.filter(node, input, predicate)?, None, "filter")
            }
            // A `RowPolicy` is written exactly as a `Filter` with the same predicate over the
            // same input (E4-6.11).
            Operation::RowPolicy(row_policy) => (
                self.filter(node, row_policy.input(), row_policy.predicate())?,
                None,
                "filter",
            ),
            Operation::ShiftedFilter {
                input,
                predicate,
                range,
            } => (
                self.shifted_filter(node, input, predicate.as_ref(), range)?,
                None,
                "filter",
            ),
            Operation::Aggregate {
                input,
                keys,
                components,
            } => (
                self.aggregate(node, input, keys, components)?,
                None,
                "aggregate",
            ),
            Operation::Project { input, expressions } => {
                (self.project(node, input, expressions)?, None, "project")
            }
            Operation::Rank { input, rankings } => {
                (self.rank(node, input, rankings)?, None, "rank")
            }
            Operation::Sort { input, items } => {
                let (body, ordering) = self.sort(node, input, items)?;
                (body, Some(ordering), "sort")
            }
            Operation::Limit { input, rows } => {
                let (body, ordering) = self.limit(node, input, *rows)?;
                (body, ordering, "limit")
            }
            _ => {
                let (body, kind) = self.relation_step(node)?;
                (body, None, kind)
            }
        };
        Ok(step)
    }

    /// Adds the step `body` of `kind` and returns its quoted name.
    pub(crate) fn push_step(&mut self, kind: &str, body: SelectBody) -> String {
        let name = quote(&format!("menura_{}_{kind}", self.steps.len() + 1));
        self.steps.push((name.clone(), body));
        name
    }

    /// The body and kind of a node that reads, joins, deduplicates or combines rows: `Scan`,
    /// `Join`, `Deduplicate`, `SemiJoin`, `Stitch`, `Lookup`, `ToDate`, `Window`, `Population`,
    /// `Periods` and `Snapshot`, and the nodes of integrity checks.
    fn relation_step(
        &mut self,
        node: &'input PlanNode,
    ) -> Result<(SelectBody, &'static str), GenerateError> {
        match node.operation() {
            Operation::Scan {
                dataset,
                row_identity,
            } => {
                let role = ScanRole {
                    column_prefix: self.column_prefix.take(),
                    row_identity: row_identity.as_ref(),
                };
                Ok((self.scan(node, dataset, role)?, "scan"))
            }
            Operation::Join { .. } => {
                let join = JoinInputs::of(node)
                    .ok_or_else(|| error(InvariantViolation::NodeOutsideSlice, node))?;
                Ok((self.join(node, &join)?, "join"))
            }
            Operation::RelationJoin { .. } => Ok((self.relation_join(node)?, "join")),
            Operation::Deduplicate {
                input,
                group,
                identity,
            } => Ok((
                self.deduplicate(node, input, group, identity)?,
                "deduplicate",
            )),
            Operation::SemiJoin { .. } => Ok((self.semi_join(node)?, "semijoin")),
            Operation::Stitch { .. } => Ok((self.stitch_node(node)?, "stitch")),
            Operation::Lookup { .. } => Ok((self.lookup_node(node)?, "lookup")),
            Operation::ToDate { .. } => Ok((self.repeat_to_date(node)?, "todate")),
            Operation::Window { .. } => Ok((self.repeat_window(node)?, "window")),
            Operation::Population { .. } => Ok((self.population(node)?, "population")),
            Operation::Periods { .. } => Ok((self.periods(node)?, "periods")),
            Operation::Snapshot { .. } => Ok((self.snapshot(node)?, "snapshot")),
            _ => self.check_step(node),
        }
    }

    /// Keys, then components cast to their fixed result type (E6-4.5), a recomposed one to the
    /// result type of its base component (E6-4.15), grouped by the keys.
    fn aggregate(
        &mut self,
        node: &'input PlanNode,
        input: &'input PlanNode,
        keys: &[NamedExpression],
        components: &[AggregateComponent],
    ) -> Result<SelectBody, GenerateError> {
        let written = self.write_shared(input)?;
        self.parameters.start_node(node.origin());
        let columns = Columns::Input(input.schema());
        let mut items = Vec::new();
        for key in keys {
            let value = self.expression(node, columns, &key.expression)?;
            items.push(format!("{value} AS {}", quote(key.name.as_str())));
        }
        for component in components {
            let mut writer = self.writer(node, columns);
            let call = match &component.recomposition {
                Some(recomposition) => {
                    writer.recomposed(&component.call, component.filter.as_ref(), recomposition)?
                }
                None => writer.aggregate(&component.call, component.filter.as_ref())?,
            };
            let value = cast_column(node, component.name.as_str(), &call)?;
            items.push(format!("{value} AS {}", quote(component.name.as_str())));
        }
        let clauses = if keys.is_empty() {
            Vec::new()
        } else {
            let ordinals: Vec<String> = (1..=keys.len())
                .map(|ordinal| ordinal.to_string())
                .collect();
            vec![format!("GROUP BY {}", ordinals.join(", "))]
        };
        Ok(SelectBody {
            items,
            from: written.name,
            clauses,
        })
    }

    /// Each output column; a computed one is cast to its type (E6-4.5), and the divisions of a
    /// derived formula follow its `on_division_by_zero` (E6-4.6a).
    fn project(
        &mut self,
        node: &'input PlanNode,
        input: &'input PlanNode,
        expressions: &'input [NamedExpression],
    ) -> Result<SelectBody, GenerateError> {
        let written = self.write(input)?;
        self.parameters.start_node(node.origin());
        let mut items = Vec::new();
        for named in expressions {
            let writer = self.writer(node, Columns::Input(input.schema()));
            let mut writer = match &named.derived {
                Some(formula) => {
                    writer.in_derived_metric(&formula.metric, formula.on_division_by_zero)
                }
                None => writer,
            };
            let value = writer.write(&named.expression)?;
            let value = match named.expression {
                Expression::Reference(_) => value,
                _ => cast_column(node, named.name.as_str(), &value)?,
            };
            items.push(format!("{value} AS {}", quote(named.name.as_str())));
        }
        Ok(SelectBody {
            items,
            from: written.name,
            clauses: Vec::new(),
        })
    }

    fn sort(
        &mut self,
        node: &'input PlanNode,
        input: &'input PlanNode,
        items: &[SortItem],
    ) -> Result<(SelectBody, String), GenerateError> {
        let written = self.write(input)?;
        self.parameters.start_node(node.origin());
        let terms = items
            .iter()
            .map(|item| sort_term(node, input.schema(), item))
            .collect::<Result<Vec<_>, _>>()?;
        let ordering = format!("ORDER BY {}", terms.join(", "));
        let body = SelectBody {
            items: pass_through(node, input.schema())?,
            from: written.name,
            clauses: vec![ordering.clone()],
        };
        Ok((body, ordering))
    }

    /// `LIMIT n`, after the order of the `Sort` below it, restated (E6-4.11: `n` is a literal).
    fn limit(
        &mut self,
        node: &'input PlanNode,
        input: &'input PlanNode,
        rows: u64,
    ) -> Result<(SelectBody, Option<String>), GenerateError> {
        let written = self.write(input)?;
        self.parameters.start_node(node.origin());
        let mut clauses: Vec<String> = written.ordering.iter().cloned().collect();
        clauses.push(format!("LIMIT {rows}"));
        let body = SelectBody {
            items: pass_through(node, input.schema())?,
            from: written.name,
            clauses,
        };
        Ok((body, written.ordering))
    }

    pub(crate) fn writer<'step>(
        &'step mut self,
        node: &'input PlanNode,
        columns: Columns<'input>,
    ) -> ExpressionWriter<'input, 'step> {
        ExpressionWriter::new(
            self.environment,
            columns,
            node.origin(),
            &mut self.parameters,
        )
    }

    pub(crate) fn expression(
        &mut self,
        node: &'input PlanNode,
        columns: Columns<'input>,
        expression: &Expression,
    ) -> Result<String, GenerateError> {
        self.writer(node, columns).write(expression)
    }
}

/// The only select item of a step that passes through no column, such as the `Filter` over a
/// `Scan` with no columns: a constant, so that the step is valid SQL and the later nodes still
/// count its rows (E6-4.4). Its name is never read.
pub(crate) const EMPTY_STEP_ITEM: &str = "TRUE AS \"menura.row\"";

/// The columns of `node`, each read unchanged from `input`; the constant `EMPTY_STEP_ITEM`
/// when `node` has no column.
pub(crate) fn pass_through(
    node: &PlanNode,
    input: &OutputSchema,
) -> Result<Vec<String>, GenerateError> {
    if node.schema().columns().is_empty() {
        return Ok(vec![EMPTY_STEP_ITEM.to_owned()]);
    }
    node.schema()
        .columns()
        .iter()
        .map(|column| {
            let known = input
                .columns()
                .iter()
                .any(|candidate| candidate.name == column.name);
            if known {
                Ok(quote(column.name.as_str()))
            } else {
                Err(error(InvariantViolation::UnknownColumn, node))
            }
        })
        .collect()
}

/// The columns of `node` that its step carries (E6-4.14), each read unchanged from `input`;
/// the constant `EMPTY_STEP_ITEM` when it carries none.
pub(crate) fn carried_through(
    node: &PlanNode,
    input: &OutputSchema,
    carried: &CarriedColumns,
) -> Result<Vec<String>, GenerateError> {
    let items: Vec<String> = pass_through(node, input)?
        .into_iter()
        .zip(node.schema().columns())
        .filter(|(_, column)| carried.carries(node, &column.name))
        .map(|(item, _)| item)
        .collect();
    if items.is_empty() {
        return Ok(vec![EMPTY_STEP_ITEM.to_owned()]);
    }
    Ok(items)
}

/// `"column" ASC NULLS FIRST`: the NULL order is always written (E6-4.8, E6-7.15); a float or
/// a `uuid` sorts as E6-7.14 states.
fn sort_term(
    node: &PlanNode,
    input: &OutputSchema,
    item: &SortItem,
) -> Result<String, GenerateError> {
    let Some(column) = input
        .columns()
        .iter()
        .find(|column| column.name == item.column)
    else {
        return Err(error(InvariantViolation::UnknownColumn, node));
    };
    let direction = match item.direction {
        Direction::Asc => "ASC",
        Direction::Desc => "DESC",
    };
    let nulls = match item.nulls {
        NullsOrder::First => "NULLS FIRST",
        NullsOrder::Last => "NULLS LAST",
    };
    Ok(sort_terms(
        &quote(item.column.as_str()),
        &column.logical_type,
        direction,
        nulls,
    ))
}

/// `value` cast to the type of the column `name` of `node`, NULL kept and an integer checked
/// (E6-7.2, E6-7.9).
pub(crate) fn cast_column(
    node: &PlanNode,
    name: &str,
    value: &str,
) -> Result<String, GenerateError> {
    let column = node
        .schema()
        .columns()
        .iter()
        .find(|column| column.name.as_str() == name)
        .ok_or_else(|| error(InvariantViolation::UnknownColumn, node))?;
    cast_sql(value, &column.logical_type)
        .ok_or_else(|| error(InvariantViolation::UnsupportedType, node))
}

/// The error `violation` in `node`.
pub(crate) fn error(violation: InvariantViolation, node: &PlanNode) -> GenerateError {
    GenerateError::new(violation, node.origin())
}
