//! The public functions `compile_request` and `explain_request`: `compile` and `explain` with
//! the compile options and the result binding of a [`CompileRequest`] (architecture section 3.5,
//! QRY-8).

use crate::compile::{Compilation, CompileResult, compile_with_binding};
use crate::explain::explain_with_binding;
use crate::handle::Handle;
use crate::request::CompileRequest;

/// Compiles the query document `query` as [`compile`](crate::compile()) does, with the options
/// of `request`, reading a wide-table query under its result binding (QRY-8.1). Under `sql` the
/// compilation is the one `compile` returns.
///
/// # Errors
///
/// The errors of `compile`, and those of the JSON result binding: `E_INVALID_QUERY` at `/sql`
/// for a SQL-form query (QRY-8.5) and `E_NAME_COLLISION` at the later of two outputs of the same
/// name (QRY-8.4, E4-9.3).
///
/// # Example
///
/// ```
/// use menura_core::{CompileRequest, CompileResult, LoadOptions, compile_request, load};
/// # let model = include_bytes!("../tests/fixtures/shop/model.yaml");
/// # let catalog_schema = include_bytes!("../tests/fixtures/shop/catalog-schema.json");
///
/// let handle = load(model, catalog_schema, None, &LoadOptions::default()).unwrap();
/// let query = br#"{"contract": "menura.query", "contract_version": "1.1.0",
///     "time_zone": "UTC", "query": {"dimensions": ["orders.region"]}}"#;
/// let context = br#"{"contract": "menura.security_context", "contract_version": "1.1.0",
///     "subject": "user-1", "roles": ["admin"], "attributes": {}}"#;
/// let request = CompileRequest::from_json(br#"{"result_binding": "json"}"#).unwrap();
/// let CompileResult::Plan(plan) = compile_request(&handle, query, context, &request).result
/// else {
///     panic!("the query compiles");
/// };
/// assert_eq!(plan.result_schema[0].name, "orders.region");
/// assert_eq!(plan.result_schema[0].expression.as_deref(), Some("orders.region"));
/// ```
#[must_use]
pub fn compile_request(
    handle: &Handle,
    query: &[u8],
    security_context: &[u8],
    request: &CompileRequest,
) -> Compilation {
    compile_with_binding(
        handle,
        query,
        security_context,
        &request.options,
        request.result_binding,
    )
}

/// Explains the query document `query` as [`explain`](crate::explain()) does, with the options of
/// `request`, reading a wide-table query under its result binding (QRY-8.1). The explanation is
/// the document [`compile_request`] returns, without its SQL and parameters (PLN-8.1).
///
/// # Errors
///
/// The compile error [`compile_request`] returns for the same inputs (PLN-8.2).
#[must_use]
pub fn explain_request(
    handle: &Handle,
    query: &[u8],
    security_context: &[u8],
    request: &CompileRequest,
) -> CompileResult {
    explain_with_binding(
        handle,
        query,
        security_context,
        &request.options,
        request.result_binding,
    )
}
