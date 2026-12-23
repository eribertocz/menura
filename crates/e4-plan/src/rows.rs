//! The rows of a branch before its aggregation (E4-4 steps 1 to 5): the home `Scan` of its
//! visible rows, the joins of its join tree, the query-filter `Filter`, the `Project` of the
//! expression dimensions of the SQL form and, when the branch joins and has components, the
//! `Deduplicate`.

use std::collections::BTreeSet;

use menura_contracts::types::catalog::CatalogSchemaDocument;
use menura_model::internal_model::{Dataset, InternalModel, NormalizedName};
use menura_representations::logical_plan::{AggregateComponent, NamedExpression, PlanNode};
use menura_representations::origin::Origin;
use menura_representations::paths::Branch;
use menura_security::AdmittedSecurityContext;

use crate::columns::read_fields;
use crate::dimensions::ComputedDimensions;
use crate::error::PlanError;
use crate::instance_reads::InstanceReads;
use crate::layout::Layout;
use crate::nodes::{component_expression, compute_dimensions, deduplicate};
use crate::plan_index::PlanIndex;
use crate::query_filter::QueryPredicate;
use crate::to_date::ToDateStep;
use crate::window::WindowStep;
use crate::{followed, joins, policy_visits, scan, visibility};

/// Where the rows of a branch are read from.
pub(crate) struct BranchSource<'input> {
    /// The branch.
    pub(crate) branch: &'input Branch,
    /// Its home dataset.
    pub(crate) home: &'input Dataset,
    /// Its join instances and their columns.
    pub(crate) layout: &'input Layout<'input>,
    /// The user whose row policies apply.
    pub(crate) security: &'input AdmittedSecurityContext,
    /// The model.
    pub(crate) model: &'input InternalModel,
    /// The per-model index of `model`.
    pub(crate) index: &'input PlanIndex,
    /// The admitted catalog schema.
    pub(crate) catalog: &'input CatalogSchemaDocument,
    /// Whether the query has a `reference_time` (E4-6.9b).
    pub(crate) has_reference_time: bool,
    /// The visible rows already planned in the plan (E4-6.5c).
    pub(crate) shared: &'input visibility::SharedVisibleRows,
}

/// What the rows must provide, and which rows to keep.
pub(crate) struct RowsRequest<'request> {
    /// The `Aggregate` keys of the branch.
    pub(crate) keys: &'request [NamedExpression],
    /// The expression dimensions the keys read, when the query has any.
    pub(crate) computed: Option<&'request ComputedDimensions>,
    /// The components of the branch.
    pub(crate) components: &'request [AggregateComponent],
    /// Other home fields the rows must provide, by normalized name.
    pub(crate) fields: &'request [NormalizedName],
    /// The query filter, with the element it comes from.
    pub(crate) predicate: Option<QueryPredicate>,
    /// The rows that take the place of the visible home rows, built from the home columns
    /// the rows read: the rows added for `missing: zero` (E4-7.6). `None` reads the home
    /// rows.
    pub(crate) replaced_home: Option<&'request ReplacedHome<'request>>,
    /// The `ToDate` of a branch of a `period_to_date` context query, which follows the query
    /// filters and precedes the `Deduplicate`, whose group then reads its period (E4-8.5).
    pub(crate) to_date: Option<&'request ToDateStep>,
    /// The `Window` of a branch of a window query, which follows the query filters and
    /// precedes the `Deduplicate`, whose group then reads its period (WIN-6.2).
    pub(crate) window: Option<&'request WindowStep>,
}

/// Builds the rows that take the place of the home rows, with the given home columns.
pub(crate) type ReplacedHome<'build> =
    dyn Fn(&[NormalizedName]) -> Result<PlanNode, PlanError> + 'build;

/// The rows of the branch of `source` for `request`: its visible home rows, joined along its
/// join tree, filtered by the predicate, with its expression dimensions computed, repeated by
/// its `ToDate` or its `Window` when it has one, then
/// deduplicated per (key values, home row) when the
/// branch joins and has components (E4-4.0a to E4-4.0f). Replaced home rows are joined and
/// filtered the same way, and never deduplicated: they have no home row identity.
///
/// # Errors
///
/// `ESEC-02` and `EQRY-03` from the row policies (E4-6.9, E4-6.9b), and an internal error for
/// an input the stages before E4 never produce.
pub(crate) fn branch_rows(
    source: &BranchSource<'_>,
    request: RowsRequest<'_>,
) -> Result<PlanNode, PlanError> {
    let (home, layout, model, catalog) = (source.home, source.layout, source.model, source.catalog);
    let graph = followed::PolicyGraph::new(model, source.index.policies());
    let row_filters = policy_visits::row_filters(
        home,
        model,
        &graph,
        source.security,
        source.has_reference_time,
    )?;
    let visibility = visibility::Visibility {
        model,
        graph: &graph,
        filters: &row_filters,
        catalog,
        shared: source.shared,
    };
    let (above, read) = rows_read(&request, layout, home, &visibility)?;
    let reads = InstanceReads::split(layout, &read);
    let home_reads = &reads.home;
    let (mut node, identity) = if let Some(replaced) = request.replaced_home {
        (replaced(home_reads)?, None)
    } else {
        let deduplicated = !source.branch.join_tree.is_empty() && !request.components.is_empty();
        let identity = deduplicated.then(|| layout.identity());
        let scan = scan::scan(home, home_reads, catalog, identity)?;
        (visibility.visible_rows(scan, home, None)?, identity)
    };
    let mut above: BTreeSet<&str> = above.iter().map(NormalizedName::as_str).collect();
    above.insert(layout.identity().as_str());
    node = joins::join_instances(node, layout, &reads, &above, &visibility)?;
    if let Some(predicate) = request.predicate {
        node = predicate.filter(node);
    }
    if let Some(computed) = request.computed {
        node = compute_dimensions(node, computed)?;
    }
    let steps = (request.to_date, request.window);
    let (mut node, group) = repeated(node, request.keys, steps, home)?;
    if let Some(identity) = identity {
        let origin = Origin::Model(home.location.clone());
        node = deduplicate(node, group, identity.clone(), origin);
    }
    Ok(node)
}

/// `node` repeated by the `ToDate` or the `Window` of `steps`, when there is one, and the
/// group of its `Deduplicate`: `keys`, or the keys of the step, whose time key reads the period
/// (E4-8.5, WIN-6.2).
fn repeated<'request>(
    node: PlanNode,
    keys: &'request [NamedExpression],
    steps: (Option<&'request ToDateStep>, Option<&'request WindowStep>),
    home: &Dataset,
) -> Result<(PlanNode, &'request [NamedExpression]), PlanError> {
    let origin = Origin::Model(home.location.clone());
    let fail = |violation| PlanError::invariant(violation, &origin);
    match steps {
        (Some(step), _) => Ok((step.node(node, origin.clone()).map_err(fail)?, &step.keys)),
        (None, Some(step)) => Ok((step.node(node, origin.clone()).map_err(fail)?, &step.keys)),
        (None, None) => Ok((node, keys)),
    }
}

/// The columns the nodes over the joins read, then every column the rows read: the fields
/// of `request`, those of its expression dimensions instead of the columns that compute them,
/// the time value of its `ToDate` or `Window`, then also the join keys and the fields of the
/// row policies of the home dataset and of each join instance.
fn rows_read(
    request: &RowsRequest<'_>,
    layout: &Layout<'_>,
    home: &Dataset,
    visibility: &visibility::Visibility<'_>,
) -> Result<(Vec<NormalizedName>, Vec<NormalizedName>), PlanError> {
    let mut read = fields_read(request.keys, request.components, request.predicate.as_ref());
    if let Some(computed) = request.computed {
        read.retain(|name| {
            !computed
                .expressions
                .iter()
                .any(|dimension| dimension.name.as_str() == name.as_str())
        });
        for dimension in &computed.expressions {
            read_fields(&dimension.expression, &mut read);
        }
    }
    read.extend(request.fields.iter().cloned());
    let steps = request.to_date.map(ToDateStep::dimension);
    let steps = steps
        .into_iter()
        .chain(request.window.map(WindowStep::dimension));
    read.extend(steps.map(|column| NormalizedName::new(column.as_str())));
    let above = read.clone();
    read.extend(joins::join_reads(layout));
    read.extend(visibility.fields(home)?);
    for instance in layout.instances() {
        read.extend(visibility.instance_fields(instance.dataset, &instance.prefix)?);
    }
    Ok((above, read))
}

/// The fields the keys, the components and the query predicate read.
fn fields_read(
    keys: &[NamedExpression],
    components: &[AggregateComponent],
    query_predicate: Option<&QueryPredicate>,
) -> Vec<NormalizedName> {
    let mut read = Vec::new();
    for key in keys {
        read_fields(&key.expression, &mut read);
    }
    for component in components {
        read_fields(&component_expression(component), &mut read);
    }
    for expression in query_predicate
        .into_iter()
        .flat_map(QueryPredicate::expressions)
    {
        read_fields(expression, &mut read);
    }
    read
}
