//! `WQRY-01` for the former contract name and the former extension namespace (E1-2.4),
//! `WQRY-03` for the deprecated `vendor_name: COMMON` (MDL-2.6), and `WQRY-02` for the
//! deprecated member `filter` (QRY-3.5).

use menura_contracts::types::query::{
    Namespace, QueryContract, QueryDocument, QueryForm, VendorName,
};
use menura_contracts::{ContractKind, FORMER_NAMESPACE, NAMESPACE};

use crate::error::{ParseWarning, ParseWarningCode};
use crate::pointer;

/// The warnings of an admitted query: the `WQRY-01` of `/contract` first, then that of each
/// extension read through the former namespace, in index order, then the `WQRY-03` of each
/// extension written with `vendor_name: COMMON`, in index order, then the `WQRY-02` of the
/// deprecated `filter` (E1-2.4).
pub(crate) fn former_name_warnings(document: &QueryDocument) -> Vec<ParseWarning> {
    let contract = (document.contract == QueryContract::FormerQuery).then(|| ParseWarning {
        kind: ParseWarningCode::FormerName,
        pointer: "/contract".to_owned(),
        message: format!(
            "the contract name `{}` is deprecated and removed at 1.0.0; use `{}`",
            ContractKind::Query.former_contract_name(),
            ContractKind::Query.contract_name()
        ),
    });
    let extensions = match &document.form {
        QueryForm::WideTable(query) => query.nonportable_extensions.as_deref().unwrap_or_default(),
        QueryForm::Sql(_) => &[],
    };
    let namespaces = extensions
        .iter()
        .enumerate()
        .filter(|(_, extension)| extension.data.namespace == Namespace::FormerName)
        .map(|(index, _)| ParseWarning {
            kind: ParseWarningCode::FormerName,
            pointer: pointer::extension_member(index, "namespace"),
            message: format!(
                "the extension namespace `{FORMER_NAMESPACE}` is deprecated and removed at \
                 1.0.0; use `{NAMESPACE}`"
            ),
        });
    let vendors = extensions
        .iter()
        .enumerate()
        .filter(|(_, extension)| extension.vendor_name == VendorName::Common)
        .map(|(index, _)| ParseWarning {
            kind: ParseWarningCode::DeprecatedVendor,
            pointer: format!("{}/vendor_name", pointer::item(pointer::EXTENSIONS, index)),
            message: "the extension's `vendor_name: COMMON` is deprecated and removed at 2.0.0; \
                      use `MENURA`"
                .to_owned(),
        });
    contract
        .into_iter()
        .chain(namespaces)
        .chain(vendors)
        .chain(deprecated_filter_warning(document))
        .collect()
}

/// The `WQRY-02` of a wide-table query that writes the deprecated member `filter`, at
/// `/query/filter` (QRY-3.5).
fn deprecated_filter_warning(document: &QueryDocument) -> Option<ParseWarning> {
    match &document.form {
        QueryForm::WideTable(query) if query.filter.is_some() => Some(ParseWarning {
            kind: ParseWarningCode::DeprecatedFilter,
            pointer: pointer::FILTER.to_owned(),
            message: "the query member `filter` is deprecated and removed at 2.0.0; write its \
                      text as the one entry of `filters`"
                .to_owned(),
        }),
        _ => None,
    }
}
