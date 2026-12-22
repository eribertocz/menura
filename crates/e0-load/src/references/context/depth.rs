//! `E0C-64`, `E0C-65`, `E0C-77` and `E0C-78`: what a context or window base reads through
//! derived metrics (CTX-5.1.3, WIN-3.3, WIN-3.4).
//!
//! Version 1 allows one level of modified metrics, so a base that is a context or window
//! metric, or reads one through derived metrics, is `E0C-64` for a context metric and `E0C-77`
//! for a window metric. A running total or a window of snapshots has no meaning, so a
//! `period_to_date` base that is semi-additive, or reads a semi-additive metric through derived
//! metrics, is `E0C-65`, and any such window base is `E0C-78`.

use menura_model::expression::Reference;

use super::Model;
use crate::extensions::additivity::DeclaredAdditivity;
use crate::extensions::context::{ContextDeclaration, Modifier};
use crate::extensions::{ExtensionCode, Extensions};
use crate::hashing::HashSet;
use crate::names::Name;
use crate::outline::ElementOutline;
use crate::pointer::JsonPointer;
use crate::references::walk::metric_aggregates;

/// The base `base` and every metric it reads through derived metrics, recursively, each once:
/// the base first, then in the order of a depth-first walk of the `AGG(…)` terms. Only a
/// derived metric is walked into; a term that names no metric is reported by E0C-32.
pub(super) fn read_metrics<'model, 'document>(
    model: &Model<'model, 'document>,
    base: &'model ElementOutline<'document>,
) -> Vec<&'model ElementOutline<'document>> {
    let mut seen: HashSet<&JsonPointer> = HashSet::from_iter([&base.pointer]);
    let mut read = vec![base];
    let mut pending = vec![base];
    while let Some(metric) = pending.pop() {
        if !model.derived.contains(&metric.pointer) {
            continue;
        }
        let Some(tree) = model.trees.get(&metric.pointer) else {
            continue;
        };
        for term in metric_aggregates(tree) {
            if let Some(input) = named_metric(model, term)
                && seen.insert(&input.pointer)
            {
                read.push(input);
                pending.push(input);
            }
        }
    }
    read
}

/// The metric `AGG(term)` names: a model metric, or a dataset metric of the development
/// format, compared under E0D-1.1 and E0D-1.3.
fn named_metric<'model, 'document>(
    model: &Model<'model, 'document>,
    term: &Reference,
) -> Option<&'model ElementOutline<'document>> {
    let name = Name::of(&term.name);
    match &term.qualifier {
        None => model.metrics.get(&name).copied(),
        Some(dataset) => model
            .datasets
            .get(&Name::of(dataset))?
            .metrics
            .iter()
            .find(|metric| metric.name.as_ref().is_some_and(|found| found.name == name)),
    }
}

/// The `E0C-64` or `E0C-77` problem of a base whose metrics `read` ([`read_metrics`]) hold a
/// context or window metric. A derived base that reads back the metric that declares it is a
/// cycle, reported as `E0C-34` by E0.f (CTX-5.1.5, WIN-8.1.2), not a second level.
pub(super) fn nested_context_problem(
    extensions: &Extensions,
    declaration: &ContextDeclaration,
    read: &[&ElementOutline<'_>],
) -> Option<(ExtensionCode, String)> {
    let (base, through) = read.split_first()?;
    let kind = declaration.modifier.kind_name();
    let message = if extensions.is_modified_metric(&base.pointer) {
        format!(
            "`base` `{}` is itself a {} metric; a {kind} metric has one level",
            declaration.base,
            modified_kind(extensions, base)
        )
    } else {
        let nested = through.iter().find(|metric| {
            metric.pointer != declaration.metric && extensions.is_modified_metric(&metric.pointer)
        })?;
        format!(
            "`base` `{}` reads the {} metric `{}` through derived metrics; a {kind} metric has one level",
            declaration.base,
            modified_kind(extensions, nested),
            written_name(nested)
        )
    };
    let code = if declaration.modifier.is_window() {
        ExtensionCode::NestedWindow
    } else {
        ExtensionCode::NestedContext
    };
    Some((code, message))
}

/// `window` or `context`: the kind of the modified metric `metric`, for messages.
fn modified_kind(extensions: &Extensions, metric: &ElementOutline<'_>) -> &'static str {
    if extensions.is_window_metric(&metric.pointer) {
        "window"
    } else {
        "context"
    }
}

/// The `E0C-65` problem of a `period_to_date` metric, or the `E0C-78` problem of a window
/// metric, whose base reads, among the metrics `read` ([`read_metrics`]), a semi-additive
/// metric.
pub(super) fn running_total_problem(
    extensions: &Extensions,
    declaration: &ContextDeclaration,
    read: &[&ElementOutline<'_>],
) -> Option<(ExtensionCode, String)> {
    let (code, what) = match declaration.modifier {
        Modifier::PeriodToDate(_) => (ExtensionCode::SemiAdditiveRunningTotal, "a running total"),
        Modifier::Window(_) => (ExtensionCode::SemiAdditiveWindow, "a window"),
        Modifier::PriorPeriod { .. } | Modifier::ShareOfTotal(_) => return None,
    };
    let snapshot = read
        .iter()
        .find(|metric| is_semi_additive(extensions, &metric.pointer))?;
    Some((
        code,
        format!(
            "`base` `{}` reads the semi-additive metric `{}`; {what} of snapshots has no meaning",
            declaration.base,
            written_name(snapshot)
        ),
    ))
}

/// Whether the metric at `metric` declares `additivity` with `type: semi_additive`.
fn is_semi_additive(extensions: &Extensions, metric: &JsonPointer) -> bool {
    extensions.additivity.iter().any(|declaration| {
        declaration.metric == *metric
            && matches!(declaration.additivity, DeclaredAdditivity::SemiAdditive(_))
    })
}

/// The name of `metric` as written.
fn written_name<'document>(metric: &ElementOutline<'document>) -> &'document str {
    metric.name.as_ref().map_or("", |name| name.written.text)
}
