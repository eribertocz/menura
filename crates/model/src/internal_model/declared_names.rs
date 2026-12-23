//! The declared names of the datasets, fields and metrics, as the model spells them
//! (E0D-1.4): the spelling of a reference under the JSON result binding (QRY-8.3). They are
//! not part of the model hash (E0H-3).

use std::collections::BTreeMap;

use super::common::{FieldPath, NormalizedName};

/// A name as the model declares it: its identifier text, without the quotes of a delimited
/// name and with `""` read as `"`, and whether it is delimited (E0D-1.4).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DeclaredName {
    text: String,
    delimited: bool,
}

impl DeclaredName {
    /// The declared name whose identifier text is `text`, delimited or regular.
    #[must_use]
    pub fn new(text: &str, delimited: bool) -> Self {
        Self {
            text: text.to_owned(),
            delimited,
        }
    }

    /// The name as one part of a reference under the JSON result binding (QRY-8.3): bare when
    /// it is declared as a regular name whose text matches `[A-Za-z_][A-Za-z0-9_]*`, otherwise
    /// between double quotes, with every `"` inside doubled.
    ///
    /// ```
    /// use menura_model::internal_model::DeclaredName;
    /// assert_eq!(DeclaredName::new("total_amount", false).reference_part(), "total_amount");
    /// assert_eq!(DeclaredName::new("Order Lines", true).reference_part(), "\"Order Lines\"");
    /// assert_eq!(DeclaredName::new("total", true).reference_part(), "\"total\"");
    /// assert_eq!(DeclaredName::new("net-amount", false).reference_part(), "\"net-amount\"");
    /// assert_eq!(DeclaredName::new("a\"b", true).reference_part(), "\"a\"\"b\"");
    /// ```
    #[must_use]
    pub fn reference_part(&self) -> String {
        if !self.delimited && is_simple_identifier(&self.text) {
            self.text.clone()
        } else {
            format!("\"{}\"", self.text.replace('"', "\"\""))
        }
    }
}

/// Whether `text` matches `[A-Za-z_][A-Za-z0-9_]*`.
fn is_simple_identifier(text: &str) -> bool {
    let mut characters = text.chars();
    characters
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic() || first == '_')
        && characters.all(|next| next.is_ascii_alphanumeric() || next == '_')
}

/// The declared name of every dataset, field, model metric and dataset metric, by normalized
/// name. An element without an entry is spelled by its normalized name.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DeclaredNames {
    datasets: BTreeMap<NormalizedName, DeclaredName>,
    fields: BTreeMap<FieldPath, DeclaredName>,
    metrics: BTreeMap<NormalizedName, DeclaredName>,
    dataset_metrics: BTreeMap<FieldPath, DeclaredName>,
}

impl DeclaredNames {
    /// Records the declared name of the dataset `dataset`.
    pub fn add_dataset(&mut self, dataset: NormalizedName, name: DeclaredName) {
        self.datasets.insert(dataset, name);
    }

    /// Records the declared name of the field `field`.
    pub fn add_field(&mut self, field: FieldPath, name: DeclaredName) {
        self.fields.insert(field, name);
    }

    /// Records the declared name of the model metric `metric`.
    pub fn add_metric(&mut self, metric: NormalizedName, name: DeclaredName) {
        self.metrics.insert(metric, name);
    }

    /// Records the declared name of the metric `metric` of the dataset `dataset`.
    pub fn add_dataset_metric(
        &mut self,
        dataset: NormalizedName,
        metric: NormalizedName,
        name: DeclaredName,
    ) {
        self.dataset_metrics.insert(
            FieldPath {
                dataset,
                field: metric,
            },
            name,
        );
    }

    /// The reference to the field `field` under the JSON result binding: the declared names of
    /// its dataset and of the field, joined by `.` (QRY-8.3).
    ///
    /// ```
    /// use menura_model::internal_model::{DeclaredName, DeclaredNames, FieldPath, NormalizedName};
    /// let mut names = DeclaredNames::default();
    /// let field = FieldPath {
    ///     dataset: NormalizedName::new("ORDER LINES"),
    ///     field: NormalizedName::new("TOTAL"),
    /// };
    /// names.add_dataset(field.dataset.clone(), DeclaredName::new("ORDER LINES", true));
    /// names.add_field(field.clone(), DeclaredName::new("Total", false));
    /// assert_eq!(names.field_reference(&field), "\"ORDER LINES\".Total");
    /// ```
    #[must_use]
    pub fn field_reference(&self, field: &FieldPath) -> String {
        let name = part(self.fields.get(field), &field.field);
        format!("{}.{name}", self.dataset_part(&field.dataset))
    }

    /// The reference to the model metric `metric` under the JSON result binding: its declared
    /// name, one part (QRY-8.3).
    #[must_use]
    pub fn metric_reference(&self, metric: &NormalizedName) -> String {
        part(self.metrics.get(metric), metric)
    }

    /// The reference to the metric `metric` of the dataset `dataset` under the JSON result
    /// binding: the declared names of the dataset and of the metric, joined by `.` (QRY-8.3).
    #[must_use]
    pub fn dataset_metric_reference(
        &self,
        dataset: &NormalizedName,
        metric: &NormalizedName,
    ) -> String {
        let path = FieldPath {
            dataset: dataset.clone(),
            field: metric.clone(),
        };
        let name = part(self.dataset_metrics.get(&path), metric);
        format!("{}.{name}", self.dataset_part(dataset))
    }

    fn dataset_part(&self, dataset: &NormalizedName) -> String {
        part(self.datasets.get(dataset), dataset)
    }
}

/// The reference part of `declared`, or of `normalized` read as a delimited name when the
/// element has no declared name recorded.
fn part(declared: Option<&DeclaredName>, normalized: &NormalizedName) -> String {
    declared.map_or_else(
        || DeclaredName::new(normalized.as_str(), true).reference_part(),
        DeclaredName::reference_part,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn normalized(text: &str) -> NormalizedName {
        NormalizedName::new(text)
    }

    #[test]
    fn qry_8_3_a_part_is_bare_only_for_a_regular_name_of_identifier_characters() {
        let part =
            |text: &str, delimited: bool| DeclaredName::new(text, delimited).reference_part();
        assert_eq!(part("total_amount", false), "total_amount");
        assert_eq!(part("_Total9", false), "_Total9");
        assert_eq!(part("total", true), "\"total\"");
        assert_eq!(part("net-amount", false), "\"net-amount\"");
        assert_eq!(part("9lives", false), "\"9lives\"");
        assert_eq!(part("", false), "\"\"");
        assert_eq!(part("a\"b", true), "\"a\"\"b\"");
    }

    #[test]
    fn qry_8_3_references_join_the_declared_parts() {
        let mut names = DeclaredNames::default();
        names.add_dataset(
            normalized("ORDER LINES"),
            DeclaredName::new("Order Lines", true),
        );
        names.add_dataset_metric(
            normalized("ORDER LINES"),
            normalized("TOTAL"),
            DeclaredName::new("total", false),
        );
        names.add_metric(
            normalized("ORDER_COUNT"),
            DeclaredName::new("Order_Count", false),
        );
        assert_eq!(
            names.dataset_metric_reference(&normalized("ORDER LINES"), &normalized("TOTAL")),
            "\"Order Lines\".total"
        );
        assert_eq!(
            names.metric_reference(&normalized("ORDER_COUNT")),
            "Order_Count"
        );
    }

    #[test]
    fn qry_8_3_an_element_without_a_declared_name_is_spelled_by_its_normalized_name() {
        let names = DeclaredNames::default();
        let field = FieldPath {
            dataset: normalized("ORDERS"),
            field: normalized("AMOUNT"),
        };
        assert_eq!(names.field_reference(&field), "\"ORDERS\".\"AMOUNT\"");
        assert_eq!(names.metric_reference(&normalized("M")), "\"M\"");
    }
}
