//! The relation that computes the window functions of a block (SQN-6.6): the block without
//! them, compiled, followed by one `WindowFunctions` node.

use menura_e2_bind::{VirtualRelation, VirtualWindow, VirtualWindowArgument};
use menura_e4_plan::nested::{WindowArgument, WindowRequest, window_functions};
use menura_model::internal_model::NormalizedName;
use menura_representations::names::ColumnName;

use super::blocks::CompiledBlock;
use crate::compile::InternalError;
use crate::stop::{Stop, plan_stop};

/// `block`, the compiled query of `relation`, followed by the window functions `windows`;
/// each window column's lineage reads the columns of its arguments, partition and order.
///
/// # Errors
///
/// An internal error when a window function reads a column the block does not have.
pub(super) fn windowed(
    relation: &VirtualRelation,
    windows: &[VirtualWindow],
    mut block: CompiledBlock,
) -> Result<CompiledBlock, Stop> {
    let fields: Vec<NormalizedName> = relation
        .field_names()
        .into_iter()
        .take(relation.block.visible)
        .collect();
    let position = |name: &str| {
        let name = NormalizedName::new(name);
        fields.iter().position(|field| *field == name)
    };
    let requests = windows
        .iter()
        .map(|window| request(window, &position))
        .collect::<Option<Vec<_>>>()
        .ok_or_else(|| {
            InternalError::new(
                "core",
                "a window function reads a field its relation does not have",
            )
        })?;
    block.windows = requests.iter().map(read_positions).collect();
    let wrap = |plan| window_functions(plan, &requests).map_err(|error| plan_stop(&error));
    block.planned = wrap(block.planned)?;
    block.optimized = wrap(block.optimized)?;
    Ok(block)
}

/// The request for `window`, its fields at the positions `position` gives.
fn request(
    window: &VirtualWindow,
    position: &dyn Fn(&str) -> Option<usize>,
) -> Option<WindowRequest> {
    let arguments = window
        .arguments
        .iter()
        .map(|argument| match argument {
            VirtualWindowArgument::Field(name) => position(name).map(WindowArgument::Column),
            VirtualWindowArgument::Constant(expression) => {
                Some(WindowArgument::Constant(expression.clone()))
            }
        })
        .collect::<Option<Vec<_>>>()?;
    Some(WindowRequest {
        name: ColumnName::new(&window.field),
        function: window.function,
        arguments,
        partition: window
            .partition
            .iter()
            .map(|name| position(name))
            .collect::<Option<Vec<_>>>()?,
        order: window
            .order
            .iter()
            .map(|(name, direction, nulls)| Some((position(name)?, *direction, *nulls)))
            .collect::<Option<Vec<_>>>()?,
        frame: window.frame,
        origin: window.origin.clone(),
    })
}

/// The positions of the columns `request` reads, in order, each once.
fn read_positions(request: &WindowRequest) -> Vec<usize> {
    let mut positions: Vec<usize> = request
        .arguments
        .iter()
        .filter_map(|argument| match argument {
            WindowArgument::Column(position) => Some(*position),
            WindowArgument::Constant(_) => None,
        })
        .chain(request.partition.iter().copied())
        .chain(request.order.iter().map(|(position, _, _)| *position))
        .collect();
    positions.sort_unstable();
    positions.dedup();
    positions
}
