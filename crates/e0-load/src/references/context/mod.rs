//! `E0C-60`, `E0C-63`, `E0C-64` and `E0C-65`: the base and the removed fields of context metrics,
//! in E0.d (CTX-5.1.3); and `E0C-74`, `E0C-77` and `E0C-78`: the base of window metrics (WIN-8).
//!
//! `base` names a model metric, compared under E0D-1.1 and E0D-1.3, and the metric's
//! expression is exactly one `AGG(…)` term that names it. A base that names no model metric,
//! an expression of another form, and a metric that is both context and derived are `E0C-60`;
//! for a window metric, these and a window metric that is also derived or context are `E0C-74`
//! (never `E0C-60`). A base that is itself a context or window metric, or reads one through
//! derived metrics, is `E0C-64` for a context metric and `E0C-77` for a window metric; a
//! `period_to_date` base that is semi-additive, or reads such a metric through derived
//! metrics, is `E0C-65`, and any such window base is `E0C-78`; a `remove` field whose dataset
//! or field does not exist, or whose dataset is a summary (SUM-6.1.7), is `E0C-63`. Each
//! rejects the model (E0-4 table), and is located at the `data` member of the metric's entry
//! of ours (E0C-2.6).

mod depth;
mod output;

pub(crate) use output::{ContextMetric, ContextMetrics};

use depth::{nested_context_problem, read_metrics, running_total_problem};

use menura_contracts::types::audit_record::OssieFormat;
use menura_model::expression::{Expression, Reference};

use super::derived::{is_derived, metric_trees};
use super::walk::metric_aggregates;
use crate::expressions::{ExpressionPlace, parse_element_expression};
use crate::extensions::context::ContextDeclaration;
use crate::extensions::{ExtensionCode, ExtensionDiagnostic, Extensions, Problems, report_at};
use crate::hashing::{HashMap, HashSet};
use crate::names::Name;
use crate::outline::{DatasetOutline, DeclaredName, ElementOutline, outline};
use crate::pointer::{JsonPointer, position};
use crate::pointer_positions::PointerPositions;
use crate::read::Node;
use crate::structure::Structure;

/// What resolving context metrics reads: the model metrics and datasets by name, the tree
/// of every model metric that parses, and the derived model metrics among them. Summaries are left out: no model element may name them
/// (SUM-6.1.7).
struct Model<'model, 'document> {
    metrics: HashMap<&'model Name, &'model ElementOutline<'document>>,
    datasets: HashMap<&'model Name, &'model DatasetOutline<'document>>,
    trees: HashMap<&'model JsonPointer, Expression>,
    derived: HashSet<&'model JsonPointer>,
}

/// Resolves the base and the removed fields of every context and window declaration of
/// `extensions`, in the semantic model that `structure` selected in `document`.
///
/// # Errors
///
/// Returns every `E0C-60`, `E0C-63` to `E0C-65`, `E0C-74`, `E0C-77` and `E0C-78` diagnostic, at
/// most one per code and metric, in document order then by code.
pub(crate) fn resolve_context_references(
    document: &Node,
    structure: &Structure<'_>,
    extensions: &Extensions,
) -> Result<ContextMetrics, Vec<ExtensionDiagnostic>> {
    let outline = outline(
        structure.semantic_model.node,
        &structure.semantic_model.pointer,
    );
    let trees = metric_trees(structure);
    let mut datasets = first_by_name(
        outline
            .datasets
            .iter()
            .map(|dataset| (&dataset.name, dataset)),
    );
    datasets.retain(|_, dataset| !extensions.is_summary(&dataset.pointer));
    let development = structure.format == OssieFormat::Development;
    let derived = outline
        .metrics
        .iter()
        .map(|metric| &metric.pointer)
        .filter(|pointer| {
            trees.get(pointer).is_some_and(|tree| {
                is_derived(extensions, pointer, &metric_aggregates(tree), development)
            })
        })
        .collect();
    let model = Model {
        metrics: first_by_name(outline.metrics.iter().map(|metric| (&metric.name, metric))),
        datasets,
        trees,
        derived,
    };
    let mut found = ContextMetrics::default();
    let mut errors = Vec::new();
    for (metric, declaration) in declared_metrics(&outline.metrics, extensions) {
        match context_metric(&model, extensions, metric, declaration) {
            Ok(context) => found.metrics.push(context),
            Err(diagnostics) => errors.extend(diagnostics),
        }
    }
    if errors.is_empty() {
        found
            .metrics
            .sort_by_cached_key(|metric| position(document, &metric.pointer));
        return Ok(found.indexed());
    }
    errors.sort_by_cached_key(|diagnostic| {
        (position(document, &diagnostic.pointer), diagnostic.code)
    });
    Err(errors)
}

/// The first element of each name of `named`, compared under E0D-1.3.
fn first_by_name<'model, Element>(
    named: impl Iterator<Item = (&'model Option<DeclaredName<'model>>, Element)>,
) -> HashMap<&'model Name, Element> {
    let mut found = HashMap::default();
    for (name, element) in named {
        if let Some(name) = name {
            found.entry(&name.name).or_insert(element);
        }
    }
    found
}

/// Each context and window declaration of `extensions` with the model metric of `metrics`
/// that declares it, found by pointer; a declaration whose metric is not there is skipped.
fn declared_metrics<'model, 'document>(
    metrics: &'model [ElementOutline<'document>],
    extensions: &'model Extensions,
) -> impl Iterator<
    Item = (
        &'model ElementOutline<'document>,
        &'model ContextDeclaration,
    ),
> {
    let positions = PointerPositions::of(metrics.iter().map(|metric| &metric.pointer));
    extensions
        .context
        .iter()
        .chain(&extensions.window)
        .filter_map(move |declaration| {
            positions
                .position(&declaration.metric)
                .and_then(|position| metrics.get(position))
                .map(|metric| (metric, declaration))
        })
}

/// The context or window metric `metric` declared by `declaration`, or its diagnostics.
fn context_metric(
    model: &Model<'_, '_>,
    extensions: &Extensions,
    metric: &ElementOutline<'_>,
    declaration: &ContextDeclaration,
) -> Result<ContextMetric, Vec<ExtensionDiagnostic>> {
    let mut problems = Problems::new();
    let base_name = base_name(&declaration.base);
    let base = base_name
        .as_ref()
        .and_then(|name| model.metrics.get(name).copied());
    if checks_base(extensions, metric, declaration) {
        problems.extend(base_problems(
            model,
            extensions,
            metric,
            declaration,
            base_name.as_ref(),
            base,
        ));
    }
    if let Some(base) = base {
        let read = read_metrics(model, base);
        problems.extend(nested_context_problem(extensions, declaration, &read));
        problems.extend(running_total_problem(extensions, declaration, &read));
    }
    problems.extend(removed_field_problems(model, declaration));
    match (base, problems.is_empty()) {
        (Some(base), true) => Ok(ContextMetric {
            pointer: metric.pointer.clone(),
            name: metric
                .name
                .as_ref()
                .map_or_else(String::new, |name| name.written.text.to_owned()),
            base: base.pointer.clone(),
            modifier: declaration.modifier.clone(),
            diagnostic_pointer: declaration.data.clone(),
            diagnostic_location: declaration.location,
        }),
        _ => Err(report_at(&declaration.data, declaration.location, problems)),
    }
}

/// Whether the base of `declaration` is checked for `E0C-60` or `E0C-74`: always for a window,
/// and for a context metric that is not also a window metric, whose conflict is `E0C-74` only
/// (WIN-8).
fn checks_base(
    extensions: &Extensions,
    metric: &ElementOutline<'_>,
    declaration: &ContextDeclaration,
) -> bool {
    declaration.modifier.is_window() || !extensions.is_window_metric(&metric.pointer)
}

/// The `E0C-60` problems of a context metric, or the `E0C-74` problems of a window metric:
/// another extension that excludes it, a `base` that names no model metric, or an expression
/// that is not `AGG(<base>)` (CTX-5.1.3, WIN-8).
fn base_problems(
    model: &Model<'_, '_>,
    extensions: &Extensions,
    metric: &ElementOutline<'_>,
    declaration: &ContextDeclaration,
    base_name: Option<&Name>,
    base: Option<&ElementOutline<'_>>,
) -> Problems {
    let modifier = &declaration.modifier;
    let code = if modifier.is_window() {
        ExtensionCode::WindowBase
    } else {
        ExtensionCode::ContextBase
    };
    let mut problems = Problems::new();
    let mut conflict = |other: &str| {
        problems.push((
            code,
            format!(
                "the metric is marked both `{}` and `{other}`; it is one or the other",
                modifier.kind_name()
            ),
        ));
    };
    if extensions.derived_declaration(&metric.pointer).is_some() {
        conflict("derived");
    }
    if modifier.is_window() && extensions.is_context_metric(&metric.pointer) {
        conflict("context");
    }
    match (base_name, base) {
        (Some(name), Some(_)) => {
            if let Some(problem) = expression_problem(model, metric, name, declaration) {
                problems.push((code, problem));
            }
        }
        _ => problems.push((
            code,
            format!("`base` `{}` names no metric of the model", declaration.base),
        )),
    }
    problems
}

/// The name `base` writes, read with the identifier rules of E0F-9.3: a regular or a quoted
/// identifier. Any other text names no metric.
fn base_name(base: &str) -> Option<Name> {
    match parse_element_expression(base, ExpressionPlace::Extension) {
        Ok(Expression::Reference(Reference {
            qualifier: None,
            name,
        })) => Some(Name::of(&name)),
        _ => None,
    }
}

/// Why the expression of `metric` is not `AGG(<base>)`, when its expression parses; one that
/// does not parse is reported by E0.f.
fn expression_problem(
    model: &Model<'_, '_>,
    metric: &ElementOutline<'_>,
    base: &Name,
    declaration: &ContextDeclaration,
) -> Option<String> {
    let tree = model.trees.get(&metric.pointer)?;
    let names_base = matches!(
        tree,
        Expression::MetricAggregate(Reference { qualifier: None, name }) if Name::of(name) == *base
    );
    (!names_base).then(|| {
        format!(
            "the expression of a {} metric must be `AGG({})`, the AGG() of its base",
            declaration.modifier.kind_name(),
            declaration.base
        )
    })
}

/// The `E0C-63` problem of the `remove` fields of `declaration` that do not exist.
fn removed_field_problems(
    model: &Model<'_, '_>,
    declaration: &ContextDeclaration,
) -> Option<(ExtensionCode, String)> {
    let missing: Vec<String> = declaration
        .modifier
        .removed_fields()
        .iter()
        .filter(|field| {
            model
                .datasets
                .get(&field.dataset)
                .and_then(|dataset| dataset.field(&field.field))
                .is_none()
        })
        .map(|field| format!("`{}`", field.written))
        .collect();
    (!missing.is_empty()).then(|| {
        (
            ExtensionCode::RemovedFieldMissing,
            format!(
                "`remove` names fields that do not exist: {}",
                missing.join(", ")
            ),
        )
    })
}
