//! A compile request: the compile options of architecture section 3.5 and the result binding of
//! the query (QRY-8), read from one JSON object (ARC-5.7).

use menura_contracts::types::common::ResultBinding;
use serde_json::Value;

use crate::compile_options::{CompileOptions, CompileOptionsError, options_object};

/// The compile options and the result binding a compilation runs with (architecture section
/// 3.5). New options join this type, which code outside the crate builds only with
/// [`CompileRequest::new`] or [`CompileRequest::from_json`].
///
/// # Example
///
/// ```
/// use menura_core::{CompileOptions, CompileRequest, ResultBinding};
///
/// let request = CompileRequest::default();
/// assert_eq!(request.options, CompileOptions::default());
/// assert_eq!(request.result_binding, ResultBinding::Sql);
/// let json = CompileRequest::new(CompileOptions::default(), ResultBinding::Json);
/// assert_eq!(json.result_binding, ResultBinding::Json);
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct CompileRequest {
    /// The compile options.
    pub options: CompileOptions,
    /// The result binding of a wide-table query, `sql` or `json` (QRY-8.1); `sql` by default.
    pub result_binding: ResultBinding,
}

impl CompileRequest {
    /// The request of `options` under `result_binding`.
    #[must_use]
    pub fn new(options: CompileOptions, result_binding: ResultBinding) -> Self {
        Self {
            options,
            result_binding,
        }
    }

    /// Reads the request from `bytes`, a UTF-8 JSON object whose members are compile options;
    /// an option it omits takes its default (ARC-5.7).
    ///
    /// # Errors
    ///
    /// A [`CompileOptionsError`] for every document [`CompileOptions::from_json`] rejects, except
    /// that `result_binding` is also an option, whose value is `sql` or `json`.
    ///
    /// # Example
    ///
    /// ```
    /// use menura_core::{CompileRequest, ResultBinding};
    ///
    /// let request = CompileRequest::from_json(br#"{"audit": true, "result_binding": "json"}"#)?;
    /// assert!(request.options.audit);
    /// assert_eq!(request.result_binding, ResultBinding::Json);
    /// assert!(CompileRequest::from_json(br#"{"result_binding": "xml"}"#).is_err());
    /// assert!(CompileRequest::from_json(br#"{"verbose": true}"#).is_err());
    /// # Ok::<(), menura_core::CompileOptionsError>(())
    /// ```
    pub fn from_json(bytes: &[u8]) -> Result<Self, CompileOptionsError> {
        let mut request = Self::default();
        for (name, value) in &options_object(bytes)? {
            if name == "result_binding" {
                request.result_binding = result_binding(value)?;
                continue;
            }
            request.options.set(name, value).unwrap_or_else(|| {
                Err(CompileOptionsError::new(format!(
                    "`{name}` is not a compile option; the options are `dialect`, `timeout_ms`, \
                     `max_rows`, `audit`, `actor` and `result_binding`"
                )))
            })?;
        }
        Ok(request)
    }
}

fn result_binding(value: &Value) -> Result<ResultBinding, CompileOptionsError> {
    match value.as_str() {
        Some("sql") => Ok(ResultBinding::Sql),
        Some("json") => Ok(ResultBinding::Json),
        _ => Err(CompileOptionsError::new(
            "the compile option `result_binding` must be `sql` or `json`",
        )),
    }
}
