//! One value per (result group, entity) from the values of a time `Snapshot` (ADD-4.1, E4-7.1,
//! E4-7.2), with one more row that raises the first runtime condition met (E6-4.6b).

use menura_model::internal_model::{
    NullHandling, Selection, SnapshotAggregation, StaleHandling, UnexpectedHandling,
};

use super::Steps;
use menura_representations::logical_plan::SnapshotMissing;

use super::frame::{EXPECTED, Frame, PERIOD, STALE, VIOLATION};
use super::values::{VALUE, expected_join};
use crate::additivity_error::AdditivityCondition;
use crate::body::{SelectBody, text_items, union_all};
use crate::dialect::Dialect;
use crate::error::GenerateError;
use crate::snapshot::group_by;
use crate::steps::StepWriter;
use crate::typed_columns::cast_column;

/// The alias of a candidate value.
const CANDIDATE: &str = "\"menura_candidate\"";
/// The alias of the period `global_period` selects.
const SELECTED: &str = "\"menura_selected\"";

impl StepWriter<'_> {
    /// The body of the node: the reduction of the candidate values, then, when a runtime
    /// condition can occur, one row that raises the first one met.
    pub(super) fn reduce(
        &mut self,
        frame: &Frame<'_>,
        steps: &Steps,
    ) -> Result<SelectBody, GenerateError> {
        let candidates = match &steps.filled {
            Some(filled) => {
                let columns = frame.value_columns();
                let union = union_all(
                    self.dialect(),
                    select(&columns, &steps.checked),
                    &[select(&columns, filled)],
                );
                self.push_step("candidates", union)
            }
            None => steps.checked.clone(),
        };
        let body = match frame.rule.aggregation {
            SnapshotAggregation::Minimum => combined(self.dialect(), frame, &candidates, "MIN")?,
            SnapshotAggregation::Maximum => combined(self.dialect(), frame, &candidates, "MAX")?,
            SnapshotAggregation::Average => combined(self.dialect(), frame, &candidates, "AVG")?,
            SnapshotAggregation::Last(Selection::GlobalPeriod) => {
                self.global_period(frame, &candidates, &steps.values, "MAX")?
            }
            SnapshotAggregation::First(Selection::GlobalPeriod) => {
                self.global_period(frame, &candidates, &steps.values, "MIN")?
            }
            SnapshotAggregation::Last(Selection::PerEntity) => {
                per_entity(self.dialect(), frame, &candidates, "DESC")?
            }
            SnapshotAggregation::First(Selection::PerEntity) => {
                per_entity(self.dialect(), frame, &candidates, "ASC")?
            }
        };
        let branches = violations(self.dialect(), frame, steps);
        if branches.is_empty() {
            return Ok(body);
        }
        let (first, others) = branches.split_at(1);
        let dialect = self.dialect();
        let violations = union_all(dialect, first[0].clone(), others);
        let violations = self.push_step("violations", violations);
        Ok(union_all(
            dialect,
            body,
            &[raise(dialect, frame, &violations)?],
        ))
    }

    /// The value of each entity in the last (`MAX`) or first (`MIN`) period with data of its
    /// result group: the periods of the rows of the input, NULL values included (E4-7.3,
    /// ADD-4.8).
    fn global_period(
        &mut self,
        frame: &Frame<'_>,
        candidates: &str,
        values: &str,
        function: &str,
    ) -> Result<SelectBody, GenerateError> {
        let mut items = frame.keys.clone();
        let grouped = items.len();
        items.push(format!("{function}({PERIOD}) AS {PERIOD}"));
        let selected = SelectBody {
            items: text_items(items),
            from: values.to_owned(),
            clauses: group_by(grouped),
        };
        let selected = self.push_step("selected", selected);
        let dialect = self.dialect();
        let mut condition: Vec<String> = frame
            .keys
            .iter()
            .map(|key| {
                dialect
                    .join_not_distinct(&format!("{CANDIDATE}.{key}"), &format!("{SELECTED}.{key}"))
            })
            .collect();
        condition.push(format!("{CANDIDATE}.{PERIOD} = {SELECTED}.{PERIOD}"));
        let mut items = grouping(dialect, frame, |name| format!("{CANDIDATE}.{name}"), false)?;
        items.extend(cast_components(dialect, frame, |name| {
            format!("{CANDIDATE}.{name}")
        })?);
        Ok(SelectBody {
            items: text_items(items),
            from: format!("{candidates} AS {CANDIDATE}"),
            clauses: vec![format!(
                "JOIN {selected} AS {SELECTED} ON {}",
                condition.join(" AND ")
            )],
        })
    }
}

/// `SELECT columns FROM from`.
fn select(columns: &[String], from: &str) -> SelectBody {
    SelectBody {
        items: text_items(columns.to_vec()),
        from: from.to_owned(),
        clauses: Vec::new(),
    }
}

/// Each key, then each entity column, its value written by `value`. When `dialect` casts the
/// branches of a `UNION ALL` (E6-7.8), each is cast to its column type in the node and named,
/// so that every branch the reduction unites has the same types; otherwise each is the value
/// alone, named when `named`.
fn grouping(
    dialect: &dyn Dialect,
    frame: &Frame<'_>,
    value: impl Fn(&str) -> String,
    named: bool,
) -> Result<Vec<String>, GenerateError> {
    if !dialect.casts_union_branches() {
        let grouped = frame.keys.iter().chain(&frame.entity);
        return Ok(grouped
            .map(|name| {
                if named {
                    format!("{} AS {name}", value(name))
                } else {
                    value(name)
                }
            })
            .collect());
    }
    let rule = frame.rule;
    let columns = rule.keys.iter().chain(&rule.entity).map(|item| &item.name);
    columns
        .zip(frame.keys.iter().chain(&frame.entity))
        .map(|(column, name)| {
            let cast = cast_column(dialect, frame.node, column.as_str(), &value(name))?;
            Ok(format!("{cast} AS {name}"))
        })
        .collect()
}

/// Each component, cast to its column type in the node (E6-4.5), its value written by `value`.
fn cast_components(
    dialect: &dyn Dialect,
    frame: &Frame<'_>,
    value: impl Fn(&str) -> String,
) -> Result<Vec<String>, GenerateError> {
    frame
        .rule
        .components
        .iter()
        .zip(&frame.components)
        .map(|(component, name)| {
            let cast = cast_column(dialect, frame.node, component.name.as_str(), &value(name))?;
            Ok(format!("{cast} AS {name}"))
        })
        .collect()
}

/// `function` of each entity's values across its periods, per (keys, entity) (E4-7.2).
fn combined(
    dialect: &dyn Dialect,
    frame: &Frame<'_>,
    candidates: &str,
    function: &str,
) -> Result<SelectBody, GenerateError> {
    let mut items = grouping(dialect, frame, str::to_owned, false)?;
    let grouped = items.len();
    items.extend(cast_components(dialect, frame, |name| {
        format!("{function}({name})")
    })?);
    Ok(SelectBody {
        items: text_items(items),
        from: candidates.to_owned(),
        clauses: group_by(grouped),
    })
}

/// Each entity's value in its own last (`DESC`) or first (`ASC`) period with a value.
fn per_entity(
    dialect: &dyn Dialect,
    frame: &Frame<'_>,
    candidates: &str,
    direction: &str,
) -> Result<SelectBody, GenerateError> {
    let partition: Vec<String> = frame.keys.iter().chain(&frame.entity).cloned().collect();
    let partition = partition.join(", ");
    let mut items = grouping(dialect, frame, str::to_owned, false)?;
    items.extend(cast_components(dialect, frame, str::to_owned)?);
    Ok(SelectBody {
        items: text_items(items),
        from: candidates.to_owned(),
        clauses: vec![format!(
            "QUALIFY ROW_NUMBER() OVER (PARTITION BY {partition} ORDER BY {PERIOD} {direction} NULLS LAST) = 1"
        )],
    })
}

/// One branch per runtime condition the rule turns into an error, in code order (ADD-7): each
/// row is the text of a condition met.
fn violations(dialect: &dyn Dialect, frame: &Frame<'_>, steps: &Steps) -> Vec<SelectBody> {
    let metric = &frame.rule.metric;
    let text = |condition: AdditivityCondition| {
        format!("{} AS {VIOLATION}", condition.message_sql(dialect, metric))
    };
    let mut branches = Vec::new();
    if let (SnapshotMissing::Error, Some(missing)) = (&frame.time.missing, &steps.missing) {
        branches.push(select(&[text(AdditivityCondition::MissingEntity)], missing));
    }
    if frame.time.unexpected == UnexpectedHandling::Error {
        branches.push(SelectBody {
            items: text_items(vec![text(AdditivityCondition::UnexpectedRow)]),
            from: format!("{} AS {VALUE}", steps.values),
            clauses: vec![
                expected_join(frame),
                format!("WHERE {EXPECTED}.{} IS NULL", frame.expected_period),
            ],
        });
    }
    if frame.rule.nulls == NullHandling::Error {
        let any_null: Vec<String> = frame
            .components
            .iter()
            .map(|component| format!("{component} IS NULL"))
            .collect();
        let mut branch = select(&[text(AdditivityCondition::NullValue)], &steps.checked);
        branch
            .clauses
            .push(format!("WHERE {}", any_null.join(" OR ")));
        branches.push(branch);
    }
    let stale_error = matches!(
        frame.time.missing,
        SnapshotMissing::CarryForward {
            on_stale: StaleHandling::Error,
            ..
        }
    );
    if let (true, Some(filled)) = (stale_error, &steps.filled) {
        let mut branch = select(&[text(AdditivityCondition::StaleValue)], filled);
        branch.clauses.push(format!("WHERE {STALE}"));
        branches.push(branch);
    }
    branches
}

/// One row, when a condition is met, whose components raise the first one in code order, as
/// `dialect` raises it from the least text met: the texts sort in code order (E6-4.6b, E6-7.5).
/// The keys and the entity are then NULL, and every column is cast as in the reduction when
/// `dialect` casts the branches of a `UNION ALL` (E6-7.8).
fn raise(
    dialect: &dyn Dialect,
    frame: &Frame<'_>,
    violations: &str,
) -> Result<SelectBody, GenerateError> {
    let mut items = grouping(dialect, frame, |_| "NULL".to_owned(), true)?;
    let first = dialect.minimum(VIOLATION);
    let value = dialect.raise_first_condition(&first, &frame.rule.metric);
    if dialect.casts_union_branches() {
        items.extend(cast_components(dialect, frame, |_| value.clone())?);
    } else {
        items.extend(
            frame
                .components
                .iter()
                .map(|name| format!("{value} AS {name}")),
        );
    }
    Ok(SelectBody {
        items: text_items(items),
        from: violations.to_owned(),
        clauses: vec![format!("HAVING {first} IS NOT NULL")],
    })
}
