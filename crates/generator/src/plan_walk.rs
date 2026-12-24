//! The walk that writes the steps of a plan (E6-4.12): iterative, with an explicit stack, so
//! that a deep plan cannot exhaust the thread stack.
//!
//! The walk visits the inputs of each node in the order its step reads them, then writes the
//! step of the node, whose own reads of its inputs then find their steps written. It makes each
//! decision at the moment the recursive reads made it, so the statement is the same: a node is
//! skipped when its step exists at the moment it is reached, the `right_prefix` of a join is in
//! force while its right input is written, and the population a time snapshot expects is
//! written after its inputs and before the rows the snapshot carries or adds, then taken by the
//! snapshot's step.

use menura_representations::logical_plan::{Operation, PlanNode, SnapshotMissing, SnapshotOver};
use menura_representations::names::ColumnPrefix;

use crate::error::{GenerateError, InvariantViolation};
use crate::steps::{StepWriter, WrittenNode, error};
use crate::window::holds_relation_join;

/// How the step of a node reads one of its inputs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Read {
    /// The step of this node, written once (E6-4.12).
    Node,
    /// The step of an equal node already written whose step carries the same columns
    /// (E6-4.14), else a new one: the reads of `write_once`.
    Equal,
    /// As [`Read::Equal`] when the input holds a `RelationJoin`, else as [`Read::Node`]: the
    /// reads of `write_shared`.
    Shared,
}

/// One entry of the explicit stack.
enum Visit<'input> {
    /// Reach `node` as its reader reads it: skipped when its step is already written.
    Reach(&'input PlanNode, Read),
    /// Write the steps of `node`, the population a time snapshot expects, for that snapshot's
    /// step: its inputs first.
    ExpectedPopulation(&'input PlanNode),
    /// Write the step of `node`, the population a time snapshot expects, whose inputs are
    /// written.
    PopulationStep(&'input PlanNode),
    /// Set the `right_prefix` in force for the next `Scan`.
    Prefix(Option<&'input ColumnPrefix>),
    /// Write the step of `node`, whose inputs are written.
    Step(&'input PlanNode),
}

impl<'input> StepWriter<'input> {
    /// Writes the steps of `node`'s inputs, then the step of `node`; a node already written is
    /// not written again (E6-4.12).
    pub(crate) fn write(&mut self, node: &'input PlanNode) -> Result<WrittenNode, GenerateError> {
        let mut pending = vec![Visit::Reach(node, Read::Node)];
        while let Some(visit) = pending.pop() {
            match visit {
                Visit::Reach(current, read) => {
                    if !self.is_written(current, read) {
                        pending.push(Visit::Step(current));
                        pending.extend(input_visits(current).into_iter().rev());
                    }
                }
                Visit::ExpectedPopulation(current) => {
                    pending.push(Visit::PopulationStep(current));
                    pending.extend(input_visits(current).into_iter().rev());
                }
                Visit::PopulationStep(current) => {
                    let written = self.write_population(current)?;
                    self.expected_populations.insert(identity(current), written);
                }
                Visit::Prefix(prefix) => self.column_prefix = prefix,
                Visit::Step(current) => self.write_step(current)?,
            }
        }
        self.emitted
            .get(&identity(node))
            .cloned()
            .ok_or_else(|| error(InvariantViolation::NodeOutsideSlice, node))
    }

    /// Whether the read `read` of `node` finds a step already written.
    fn is_written(&self, node: &PlanNode, read: Read) -> bool {
        let equal = match read {
            Read::Node => false,
            Read::Equal => true,
            Read::Shared => holds_relation_join(node),
        };
        if equal {
            self.written
                .iter()
                .any(|(written, _)| *written == node && self.carried.same(written, node))
        } else {
            self.emitted.contains_key(&identity(node))
        }
    }

    /// Writes the step of `node`, whose inputs are written, unless it is already written.
    fn write_step(&mut self, node: &'input PlanNode) -> Result<(), GenerateError> {
        if self.emitted.contains_key(&identity(node)) {
            return Ok(());
        }
        let (body, ordering, kind) = self.step(node)?;
        let name = self.push_step(kind, body);
        let written = WrittenNode { name, ordering };
        self.written.push((node, written.clone()));
        self.emitted.insert(identity(node), written);
        Ok(())
    }
}

/// The identity of `node`, its address, which stays the same while the plan is borrowed.
fn identity(node: &PlanNode) -> usize {
    std::ptr::from_ref(node).addr()
}

/// The visits of the inputs of `node`, in the order its step reads them.
fn input_visits(node: &PlanNode) -> Vec<Visit<'_>> {
    match node.operation() {
        Operation::Join {
            left,
            right,
            right_prefix,
            ..
        } => prefixed_sides((left, right), right_prefix, Read::Node),
        Operation::RelationJoin {
            left,
            right,
            right_prefix,
            ..
        } => prefixed_sides((left, right), right_prefix, Read::Equal),
        Operation::Deduplicate { input, .. } | Operation::Aggregate { input, .. } => {
            vec![Visit::Reach(input, Read::Shared)]
        }
        Operation::Window { input, keys, .. } => vec![
            Visit::Reach(input, Read::Node),
            Visit::Reach(keys, Read::Equal),
        ],
        Operation::Snapshot { input, rule } => {
            let mut visits = vec![Visit::Reach(input.as_ref(), Read::Node)];
            if let SnapshotOver::Time(time) = &rule.over {
                visits.push(Visit::ExpectedPopulation(&time.expected));
                match &time.missing {
                    SnapshotMissing::CarryForward { carried, .. } => {
                        visits.push(Visit::Reach(carried, Read::Node));
                    }
                    SnapshotMissing::Zero { added } => visits.push(Visit::Reach(added, Read::Node)),
                    SnapshotMissing::Exclude | SnapshotMissing::Error => {}
                }
            }
            visits
        }
        // A `Project` read where a `Scan` is read is the plan of a nested query (SQN-4.6): its
        // `Scan` columns already have their names, so no prefix applies inside it.
        Operation::Project { input, .. } => {
            vec![Visit::Prefix(None), Visit::Reach(input, Read::Node)]
        }
        _ => node
            .inputs()
            .into_iter()
            .map(|input| Visit::Reach(input, Read::Node))
            .collect(),
    }
}

/// `left`, then `right` with `right_prefix` in force, each read as `read`.
fn prefixed_sides<'input>(
    (left, right): (&'input PlanNode, &'input PlanNode),
    right_prefix: &'input ColumnPrefix,
    read: Read,
) -> Vec<Visit<'input>> {
    vec![
        Visit::Reach(left, read),
        Visit::Prefix(Some(right_prefix)),
        Visit::Reach(right, read),
        Visit::Prefix(None),
    ]
}
