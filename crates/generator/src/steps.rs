//! One common table expression per plan node, in plan order (E6-4.4).

use menura_contracts::types::common::LogicalType;
use menura_model::expression::{Expression, Reference};
use std::collections::BTreeMap;

use menura_representations::logical_plan::{
    AggregateComponent, CarriedColumns, NamedExpression, Operation, OutputSchema, PlanNode,
};
use menura_representations::names::ColumnPrefix;

use crate::body::{SelectBody, text_items};
use crate::dialect::Dialect;
use crate::error::{GenerateError, InvariantViolation};
use crate::expression::{Columns, Environment, ExpressionWriter};
use crate::identifiers::quote;
use crate::join::JoinInputs;
use crate::parameters::Parameters;
use crate::scan::ScanRole;
use crate::typed_columns::cast_column;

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
    /// The step names of the population a time snapshot expects and of its periods, written
    /// by the walk at its place (E6-4.12) and taken by the snapshot's step, by the identity of
    /// the population.
    pub(crate) expected_populations: BTreeMap<usize, (String, String)>,
}

/// A step: its body, the `ORDER BY` its rows keep, and its kind.
pub(crate) type Step = (SelectBody, Option<String>, &'static str);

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
            expected_populations: BTreeMap::new(),
        }
    }

    /// A writer with no step yet whose steps carry only the columns read after them
    /// (E6-4.14), for the plan rooted at `plan`.
    pub(crate) fn pruning(environment: &'input Environment<'input>, plan: &PlanNode) -> Self {
        let mut writer = Self::new(environment);
        writer.carried = CarriedColumns::of(plan);
        writer
    }

    /// The dialect of the statement.
    pub(crate) fn dialect(&self) -> &'input dyn Dialect {
        self.environment.dialect
    }

    /// The step of `node`, after the steps of its inputs: its body, the `ORDER BY` its rows
    /// keep, and its kind.
    pub(crate) fn step(&mut self, node: &'input PlanNode) -> Result<Step, GenerateError> {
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
            Operation::Sort { input, items } => self.sort(node, input, items)?,
            Operation::Limit { input, rows } => self.limit(node, input, *rows)?,
            _ => {
                let (body, kind) = self.relation_step(node)?;
                (body, None, kind)
            }
        };
        Ok(step)
    }

    /// Adds the step `body` of `kind` and returns its quoted name.
    pub(crate) fn push_step(&mut self, kind: &str, body: SelectBody) -> String {
        let name = quote(&format!(
            "menura_{}_{kind}",
            self.steps.len().saturating_add(1)
        ));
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
            Operation::Concatenate { inputs } => {
                Ok((self.concatenate(node, inputs)?, "concatenate"))
            }
            Operation::Distinct { .. }
            | Operation::WindowFunctions { .. }
            | Operation::SetOperation { .. } => self.block_step(node),
            Operation::Lookup { .. } => Ok((self.lookup_node(node)?, "lookup")),
            Operation::ToDate { .. } => Ok((self.repeat_to_date(node)?, "todate")),
            Operation::Window { .. } => Ok((self.repeat_window(node)?, "window")),
            Operation::Population { .. } => Ok((self.population(node)?, "population")),
            Operation::Periods { .. } => Ok((self.periods(node)?, "periods")),
            Operation::Snapshot { .. } => Ok((self.snapshot(node)?, "snapshot")),
            _ => self.check_step(node),
        }
    }

    /// The step of a node only a SQL-form block plans: `Distinct`, `WindowFunctions` or
    /// `SetOperation` (SQN-5, SQN-6).
    fn block_step(
        &mut self,
        node: &'input PlanNode,
    ) -> Result<(SelectBody, &'static str), GenerateError> {
        match node.operation() {
            Operation::Distinct { input } => Ok((self.distinct(node, input)?, "distinct")),
            Operation::WindowFunctions { input, functions } => Ok((
                self.window_functions(node, input, functions)?,
                "windowfunctions",
            )),
            Operation::SetOperation {
                kind,
                all,
                left,
                right,
            } => Ok((
                self.set_operation(node, *kind, *all, left, right)?,
                "setoperation",
            )),
            _ => Err(error(InvariantViolation::NodeOutsideSlice, node)),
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
                Some(recomposition) => writer.recomposed_call(
                    &component.call,
                    component.filter.as_ref(),
                    recomposition,
                )?,
                None => writer.aggregate_call(&component.call, component.filter.as_ref())?,
            };
            let value = cast_column(self.dialect(), node, component.name.as_str(), &call)?;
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
            items: text_items(items),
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
        for (index, named) in expressions.iter().enumerate() {
            let logical_type = node
                .schema()
                .columns()
                .get(index)
                .map(|column| &column.logical_type);
            let writer = self.writer(node, Columns::Input(input.schema()));
            let mut writer = match &named.derived {
                Some(formula) => {
                    writer.in_derived_metric(&formula.metric, formula.on_division_by_zero)
                }
                None => writer,
            };
            let value = writer.write(&named.expression)?;
            let value = match &named.expression {
                Expression::Reference(reference) if !retyped(input, reference, logical_type) => {
                    value
                }
                _ => cast_column(self.dialect(), node, named.name.as_str(), &value)?,
            };
            items.push(format!("{value} AS {}", quote(named.name.as_str())));
        }
        Ok(SelectBody {
            items: text_items(items),
            from: written.name,
            clauses: Vec::new(),
        })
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

/// Whether the column of `input` that `reference` names has a logical type other than
/// `logical_type`, the type of the column of a `Project` that reads it: a `Project` that casts
/// the columns of a set operation operand (SQN-5.5).
fn retyped(input: &PlanNode, reference: &Reference, logical_type: Option<&LogicalType>) -> bool {
    input
        .schema()
        .columns()
        .iter()
        .find(|column| column.name.as_str() == reference.name.text())
        .zip(logical_type)
        .is_some_and(|(read, logical_type)| read.logical_type != *logical_type)
}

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

/// The error `violation` in `node`.
pub(crate) fn error(violation: InvariantViolation, node: &PlanNode) -> GenerateError {
    GenerateError::new(violation, node.origin())
}
