//! A set operation read as a relation (SQN-5): its operands compiled as nested queries, in
//! text order, then combined into one plan whose columns have the types of SQN-5.2.

use menura_e2_bind::{VirtualKind, VirtualRelation, set_operation_types};
use menura_e4_plan::nested::{SetOperationNode, set_operation};
use menura_representations::logical_plan::PlanNode;
use menura_security::AdmittedSecurityContext;

use super::blocks::{CompiledBlock, compile_block};
use super::windowed::windowed;
use crate::compile::Trace;
use crate::handle::Handle;
use crate::stop::{Stop, bind_stop, plan_stop};

/// Compiles the nested query of `relation`, whose subjects have the prefix `path`: its block,
/// followed by its window functions for the relation of a block's window functions (SQN-6.6),
/// or, for a set operation, each of its operands and then their combination.
///
/// # Errors
///
/// The first error of its operands, in text order; `EQRY-17` for operands whose columns do
/// not combine (SQN-5.2).
pub(super) fn compile_relation(
    handle: &Handle,
    relation: &VirtualRelation,
    path: &str,
    context: &AdmittedSecurityContext,
    trace: &mut Trace,
) -> Result<CompiledBlock, Stop> {
    let summaries = relation.kind != VirtualKind::RawRows;
    let left = compile_block(handle, &relation.block, (path, summaries), context, trace)?;
    let operation = match &relation.kind {
        VirtualKind::SetOperation(operation) => operation,
        VirtualKind::Windows(windows) => return windowed(relation, windows, left),
        _ => return Ok(left),
    };
    let right = compile_block(handle, &operation.right, (path, true), context, trace)?;
    let types = set_operation_types(
        operation.operator,
        operation.all,
        &operation.origin,
        &column_types(&left.optimized),
        &column_types(&right.optimized),
    )
    .map_err(bind_stop)?;
    let node = SetOperationNode {
        operator: operation.operator,
        all: operation.all,
        origin: &operation.origin,
    };
    let combine = |left: &PlanNode, right: &PlanNode| {
        set_operation(node, left, right, &types).map_err(|error| plan_stop(&error))
    };
    let planned = combine(&left.planned, &right.planned)?;
    let optimized = combine(&left.optimized, &right.optimized)?;
    Ok(CompiledBlock {
        planned,
        optimized,
        bound: left.bound.clone(),
        reads: Vec::new(),
        operands: vec![left, right],
        windows: Vec::new(),
    })
}

/// The logical type of each column of `plan`, in order.
fn column_types(plan: &PlanNode) -> Vec<&menura_contracts::types::common::LogicalType> {
    plan.schema()
        .columns()
        .iter()
        .map(|column| &column.logical_type)
        .collect()
}
