//! Rows 10 to 12a of E2-5: a query that names an element marked unusable in E0 fails with the
//! element's query error code (E0-4.1). Each row is checked over every named element before the
//! next row (E2-5.3).

use menura_model::internal_model::{DiagnosticCode, InternalModel, RowAccessCause, RowAccessCut};

use crate::error::{BindCode, BindDiagnostic};
use crate::model_elements::{query_errors, row_access_cut};
use crate::named::NamedElement;

/// The query error code of a dataset whose row policies cannot all be propagated (E0H-5).
const UNREACHABLE_ROW_ACCESS: &str = "E0H-01";

/// Rows 10, 11 and 12: the metric rules of E0G-2, by the code each records.
const METRIC_RULE_ROWS: [(&str, BindCode); 3] = [
    (
        "E_UNAGGREGATED_FINER_GRAIN_REFERENCE",
        BindCode::UnaggregatedFinerGrainReference,
    ),
    (
        "E_DEFERRED_WINDOWED_METRIC",
        BindCode::DeferredWindowedMetric,
    ),
    ("E_AMBIGUOUS_MEASURE_GRAIN", BindCode::AmbiguousMeasureGrain),
];

/// Rows 10 to 12a, in order, over `named`.
pub(crate) fn check_rows_10_to_12a(
    model: &InternalModel,
    named: &[NamedElement],
) -> Result<(), BindDiagnostic> {
    for (code, bind_code) in METRIC_RULE_ROWS {
        let found = named.iter().find(|element| {
            query_errors(model, &element.target)
                .iter()
                .any(|recorded| recorded.as_str() == code)
        });
        if let Some(element) = found {
            return Err(unusable(element, bind_code, code, None));
        }
    }
    for element in named {
        let first = query_errors(model, &element.target)
            .into_iter()
            .filter_map(|code| row_12a_rank(code).map(|rank| (rank, code)))
            .min();
        if let Some((_, code)) = first {
            let cut = (code.as_str() == UNREACHABLE_ROW_ACCESS)
                .then(|| row_access_cut(model, &element.target))
                .flatten();
            return Err(unusable(
                element,
                BindCode::Unusable(*code),
                code.as_str(),
                cut,
            ));
        }
    }
    Ok(())
}

/// The place of `code` in the order of row 12a: `E0B-08`, `E0B-09`, `E0D-03`–`E0D-07`,
/// `E0F-*`, `E0G-01`, `E0G-02`, `E0C-37`, `E0H-01`, then by code within a group; `None` when
/// row 12a does not report it.
fn row_12a_rank(code: &DiagnosticCode) -> Option<(u8, &str)> {
    let text = code.as_str();
    let group = match text {
        "E0B-08" => 0,
        "E0B-09" => 1,
        "E0D-03" | "E0D-04" | "E0D-05" | "E0D-06" | "E0D-07" => 2,
        _ if text.starts_with("E0F-") => 3,
        "E0G-01" => 4,
        "E0G-02" => 5,
        "E0C-37" => 6,
        "E0H-01" => 7,
        _ => return None,
    };
    Some((group, text))
}

/// The diagnostic of `element`, unusable with `code`. For `E0H-01` the message also names the
/// cause that E0 recorded (E0-4.2a).
fn unusable(
    element: &NamedElement,
    bind_code: BindCode,
    code: &str,
    cut: Option<&RowAccessCut>,
) -> BindDiagnostic {
    let cause = cut.map_or_else(String::new, row_access_cause);
    BindDiagnostic::new(
        bind_code,
        format!(
            "`{}` cannot be used: the model marks it unusable ({code}){cause}; see the load \
             warnings of the model",
            element.written
        ),
        &element.origin,
    )
}

/// The cause of `E0H-01` in the message: the dataset that reaches an unusable relationship and
/// that relationship, or the dataset of a row policy that reads an unusable field and that
/// policy (E0-4.2a).
fn row_access_cause(cut: &RowAccessCut) -> String {
    match &cut.cause {
        RowAccessCause::Relationship(relationship) => format!(
            ": the row policies reached from the dataset `{}` cannot be applied, because the \
             relationship `{}` is unusable",
            cut.dataset.as_str(),
            relationship.as_str()
        ),
        RowAccessCause::Policy(policy) => format!(
            ": the row policy `{}` of the dataset `{}` cannot be applied, because its condition \
             reads an unusable field",
            policy.as_str(),
            cut.dataset.as_str()
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rank(code: &'static str) -> Option<u8> {
        row_12a_rank(&DiagnosticCode::new(code)).map(|(group, _)| group)
    }

    #[test]
    fn e2_5_row_12a_ranks_its_codes_in_the_order_of_the_row() {
        let codes = [
            "E0B-08", "E0B-09", "E0D-05", "E0F-02", "E0G-01", "E0G-02", "E0C-37", "E0H-01",
        ];
        let ranks: Vec<Option<u8>> = codes.iter().map(|code| rank(code)).collect();
        let expected: Vec<Option<u8>> = (0..8).map(Some).collect();
        assert_eq!(ranks, expected);
    }

    #[test]
    fn e2_5_row_12a_does_not_report_a_code_outside_the_row() {
        assert_eq!(rank("E0E-01"), None);
    }
}
