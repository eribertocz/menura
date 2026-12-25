//! The `id` and `business` members of a described dataset, field or metric (SID-4.2,
//! BIZ-4.1, DSC-3.11).

use menura_contracts::types::descriptions::{Business, DatasetBusiness};
use menura_model::internal_model::Descriptions;
use serde_json::Value;

use crate::compile::InternalError;
use crate::json_form::json_value;

/// The stable id of an element with `descriptions`, written as declared: present only when the
/// element declares one (SID-4.2, DSC-3.11).
pub(super) fn id(descriptions: &Descriptions) -> Option<String> {
    descriptions.id.clone()
}

/// The business metadata of a field or metric with `descriptions`, the declared object with
/// the same members and values: present only when the element declares it (BIZ-4.1,
/// DSC-3.11).
///
/// # Errors
///
/// An [`InternalError`] when the object E0 kept does not have the shape of BIZ-2, which E0.c
/// rejects (BIZ-6.1.1).
pub(super) fn business(descriptions: &Descriptions) -> Result<Option<Business>, InternalError> {
    declared(descriptions)
        .map(|value| serde_json::from_value(value).map_err(|error| shape_error(&error)))
        .transpose()
}

/// The business metadata of a dataset with `descriptions`, as [`business`] gives it for a
/// field or metric; a dataset has no `unit` (BIZ-2.1).
///
/// # Errors
///
/// An [`InternalError`] when the object E0 kept does not have the shape of BIZ-2, which E0.c
/// rejects (BIZ-6.1.1).
pub(super) fn dataset_business(
    descriptions: &Descriptions,
) -> Result<Option<DatasetBusiness>, InternalError> {
    declared(descriptions)
        .map(|value| serde_json::from_value(value).map_err(|error| shape_error(&error)))
        .transpose()
}

/// The declared `business` object as a JSON value, strings unchanged (BIZ-3.6).
fn declared(descriptions: &Descriptions) -> Option<Value> {
    descriptions.business.as_ref().map(json_value)
}

fn shape_error(error: &serde_json::Error) -> InternalError {
    InternalError::new(
        "E0",
        format!("the internal model keeps business metadata of another shape: {error}"),
    )
}

#[cfg(test)]
mod tests {
    use menura_contracts::types::descriptions::BusinessUnit;
    use menura_model::internal_model::Descriptions;
    use menura_model::json::JsonForm;

    use super::{business, dataset_business, id};

    fn declaring(business: JsonForm) -> Descriptions {
        Descriptions {
            id: Some("Met:7f-A".to_owned()),
            business: Some(business),
            ..Descriptions::default()
        }
    }

    #[test]
    fn sid_4_2_the_id_is_written_as_declared() {
        assert_eq!(
            id(&declaring(JsonForm::object([]))).as_deref(),
            Some("Met:7f-A")
        );
        assert_eq!(id(&Descriptions::default()), None);
    }

    #[test]
    fn biz_4_1_the_business_object_keeps_its_members_and_values() {
        let declared = JsonForm::object([
            (
                "unit",
                JsonForm::object([("ucum", JsonForm::text("{orders}"))]),
            ),
            (
                "translations",
                JsonForm::object([(
                    "zh-Hant-TW",
                    JsonForm::object([(
                        "synonyms",
                        JsonForm::List(vec![JsonForm::text(" 訂單 "), JsonForm::text("Å")]),
                    )]),
                )]),
            ),
        ]);
        let found = business(&declaring(declared)).unwrap().unwrap();
        assert_eq!(found.unit, Some(BusinessUnit::Ucum("{orders}".to_owned())));
        assert_eq!(found.owner, None);
        let translations = found.translations.unwrap();
        let translation = &translations["zh-Hant-TW"];
        assert_eq!(translation.display_name, None);
        assert_eq!(translation.description, None);
        assert_eq!(
            translation.synonyms,
            Some(vec![" 訂單 ".to_owned(), "Å".to_owned()])
        );
    }

    #[test]
    fn biz_4_1_an_element_without_business_metadata_has_none() {
        assert_eq!(business(&Descriptions::default()).unwrap(), None);
        assert_eq!(dataset_business(&Descriptions::default()).unwrap(), None);
    }

    #[test]
    fn biz_4_1_a_dataset_shape_that_e0_rejects_is_an_internal_error() {
        let declared = JsonForm::object([(
            "unit",
            JsonForm::object([("currency", JsonForm::text("EUR"))]),
        )]);
        assert!(dataset_business(&declaring(declared.clone())).is_err());
        assert!(business(&declaring(declared)).unwrap().is_some());
    }
}
