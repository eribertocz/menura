//! The rows of a query or a context query: the plan of each branch up to its `Aggregate`,
//! combined by a `Stitch` when there are several (E4-4, E4-5, E4-8.2).

use menura_contracts::types::catalog::CatalogSchemaDocument;
use menura_model::internal_model::InternalModel;
use menura_representations::bound_query::BoundQuery;
use menura_representations::logical_plan::{NamedExpression, PlanNode};
use menura_representations::origin::Origin;
use menura_representations::paths::{Branch, BranchKind, Branches};
use menura_security::AdmittedSecurityContext;

use crate::error::{InvariantViolation, PlanError};
use crate::layout::Layout;
use crate::nodes::aggregate;
use crate::plan_index::PlanIndex;
use crate::query_filter::RangeShift;
use crate::to_date::{ToDatePlan, ToDateStep};
use crate::visibility::SharedVisibleRows;
use crate::window::{WindowKeys, WindowStep, window_step};
use crate::{
    dimensions, metrics, query_filter, query_policies, rows, semi_additive, slice, snapshot_grain,
    stitch,
};

/// What the rows of a query are read with: the user, the model and the catalog schema.
pub(crate) struct RowSources<'input> {
    pub(crate) security: &'input AdmittedSecurityContext,
    pub(crate) model: &'input InternalModel,
    /// The per-model index of `model`.
    pub(crate) index: &'input PlanIndex,
    pub(crate) catalog: &'input CatalogSchemaDocument,
    /// The visible rows already planned in the plan (E4-6.5c).
    pub(crate) shared: &'input SharedVisibleRows,
}

/// The rows of `query`, from its `branches`: the plan of each branch up to its `Aggregate`,
/// combined by a `Stitch` when there are several (E4-4, E4-5), whose origin is
/// `stitch_origin`. The branches of a context query take the changes of its `shape`.
pub(crate) fn query_rows(
    branches: &Branches,
    query: &BoundQuery,
    metrics: &[metrics::PlannedMetric<'_>],
    sources: &RowSources<'_>,
    stitch_origin: &Origin,
    shape: ContextShape<'_>,
) -> Result<PlanNode, PlanError> {
    let RowSources {
        security,
        model,
        index,
        ..
    } = *sources;
    let has_reference_time = query.time().reference_time.is_some();
    query_policies::check_query_policies(
        branches,
        metrics,
        model,
        index.policies(),
        security,
        has_reference_time,
    )?;
    let mut plans = branches
        .as_slice()
        .iter()
        .map(|branch| {
            let source = BranchInputs {
                branch,
                query,
                metrics,
                to_date: shape.to_date,
                range_shift: shape.range_shift,
                window: shape.window,
            };
            branch_plan(&source, sources)
        })
        .collect::<Result<Vec<_>, _>>()?;
    snapshot_grain::check_snapshot_grains(query, &snapshot_axes(branches, metrics, model)?)?;
    match plans.len() {
        0 => Err(slice::no_branch()),
        1 => plans.pop().ok_or_else(slice::no_branch),
        _ => stitch::stitch(plans, stitch_origin.clone()),
    }
}

/// How the branches of a context query differ from those of a query: the `ToDate` of a
/// `period_to_date` (E4-8.5), the shifted `date_range` of a `prior_period` (E4-8.4), and the
/// `Window` of a window query (WIN-6.2).
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct ContextShape<'input> {
    pub(crate) to_date: Option<&'input ToDatePlan>,
    pub(crate) range_shift: Option<RangeShift<'input>>,
    pub(crate) window: Option<WindowKeys<'input>>,
}

/// One branch to plan: the branch, its query and metrics, its `ToDate` in a `period_to_date`
/// context query, its shifted `date_range` in a `prior_period` one, and its `Window` in a
/// window query.
struct BranchInputs<'input> {
    branch: &'input Branch,
    query: &'input BoundQuery,
    metrics: &'input [metrics::PlannedMetric<'input>],
    to_date: Option<&'input ToDatePlan>,
    range_shift: Option<RangeShift<'input>>,
    window: Option<WindowKeys<'input>>,
}

/// The plan of a branch, up to its `Aggregate` (E4-4); with a `ToDate` or a `Window`, its
/// keys read the period t (E4-8.5, WIN-6.2).
fn branch_plan(inputs: &BranchInputs<'_>, sources: &RowSources<'_>) -> Result<PlanNode, PlanError> {
    let model = sources.model;
    let (branch, query, range_shift) = (inputs.branch, inputs.query, inputs.range_shift);
    let home = slice::home_dataset(branch, model)?;
    let home_origin = Origin::Model(home.location.clone());
    let layout = Layout::new(branch, home, model, sources.index.keys())?;
    let dimensions::BranchKeys { keys, computed } = dimensions::dimension_keys(query, &layout)?;
    let step = to_date_step(inputs.to_date, branch, &layout, &keys, &home_origin)?;
    let window_step = window_step(inputs.window, branch, &layout, &keys, &home_origin)?;
    let components = metrics::branch_components(branch, inputs.metrics, home)?;
    let source = rows::BranchSource {
        branch,
        home,
        layout: &layout,
        security: sources.security,
        model,
        index: sources.index,
        catalog: sources.catalog,
        has_reference_time: query.time().reference_time.is_some(),
        shared: sources.shared,
    };
    if let BranchKind::SemiAdditive { .. } = branch.kind {
        let (metric, declaration) = metrics::semi_additive_metric(branch, inputs.metrics)?;
        return semi_additive::semi_additive_plan(&semi_additive::SemiAdditiveBranch {
            source,
            query,
            metric,
            declaration,
            keys,
            computed,
            components,
            range_shift,
        });
    }
    let request = rows::RowsRequest {
        keys: &keys,
        computed: computed.as_ref(),
        components: &components,
        fields: &[],
        predicate: query_filter::query_predicate(query, &layout, range_shift)?,
        replaced_home: None,
        to_date: step.as_ref(),
        window: window_step.as_ref(),
    };
    let node = rows::branch_rows(&source, request)?;
    let keys = repeated_keys(keys, step, window_step);
    aggregate(node, keys, components, &home_origin)
}

/// The `ToDate` of `branch`, whose layout is `layout` and keys `keys`, in a `period_to_date`
/// context query (E4-8.5). A semi-additive branch has none, since E0 rejects a
/// `period_to_date` over a semi-additive base (`E0C-65`).
fn to_date_step(
    to_date: Option<&ToDatePlan>,
    branch: &Branch,
    layout: &Layout<'_>,
    keys: &[NamedExpression],
    origin: &Origin,
) -> Result<Option<ToDateStep>, PlanError> {
    let Some(plan) = to_date else {
        return Ok(None);
    };
    let violation = match branch.kind {
        BranchKind::SemiAdditive { .. } | BranchKind::Relation { .. } | BranchKind::Keys => {
            InvariantViolation::ContextMetric
        }
        BranchKind::Plain => match plan.step(layout, keys) {
            Ok(step) => return Ok(Some(step)),
            Err(violation) => violation,
        },
    };
    Err(PlanError::invariant(violation, origin))
}

/// The branch keys after the `ToDate` or the `Window` of a branch, whose time key reads the
/// period t; `keys` without either (E4-8.5, WIN-6.2).
fn repeated_keys(
    keys: Vec<NamedExpression>,
    to_date: Option<ToDateStep>,
    window: Option<WindowStep>,
) -> Vec<NamedExpression> {
    match (to_date, window) {
        (_, Some(window)) => window.keys,
        (Some(to_date), None) => to_date.keys,
        (None, None) => keys,
    }
}

/// The time `over` of each semi-additive branch of `branches`, in branch order, for the check
/// of `E4-03` (ADD-4.9).
fn snapshot_axes<'model>(
    branches: &'model Branches,
    metrics: &[metrics::PlannedMetric<'model>],
    model: &'model InternalModel,
) -> Result<Vec<snapshot_grain::SnapshotAxis<'model>>, PlanError> {
    let mut axes = Vec::new();
    for branch in branches.as_slice() {
        let BranchKind::SemiAdditive { .. } = branch.kind else {
            continue;
        };
        let (metric, declaration) = metrics::semi_additive_metric(branch, metrics)?;
        let Some(snapshot_grain) = declaration.snapshot_grain else {
            continue;
        };
        let home = slice::home_dataset(branch, model)?;
        let over_type = semi_additive::over_type(declaration, home).map_err(|violation| {
            PlanError::invariant(violation, &Origin::Model(metric.location.clone()))
        })?;
        axes.push(snapshot_grain::SnapshotAxis {
            over: &declaration.over,
            over_type,
            snapshot_grain,
        });
    }
    Ok(axes)
}
