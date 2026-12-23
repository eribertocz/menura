//! The compile options a case is compiled and explained with (CS-2.13, CS-2.16, CS-2.18).

use menura_core::{CompileOptions, CompileRequest};

use crate::case::Case;

/// The request `compile` runs with for `case`: its `actor` and `result_binding` (CS-2.18), and
/// `audit: true` only when it expects an audit record (CS-2.13). Every other option keeps its
/// default.
pub(crate) fn case_request(case: &Case) -> CompileRequest {
    let given = case.compile_options.as_ref();
    let options = CompileOptions {
        audit: case.expect.audit.is_some(),
        actor: given.and_then(|options| options.actor.clone()),
        ..CompileOptions::default()
    };
    let binding = given
        .and_then(|options| options.result_binding)
        .unwrap_or_default();
    CompileRequest::new(options, binding)
}

/// The request `explain` runs with: that of `compile`, with `audit: true` (CS-2.16).
pub(crate) fn explain_case_request(compile: &CompileRequest) -> CompileRequest {
    let options = CompileOptions {
        audit: true,
        ..compile.options.clone()
    };
    CompileRequest::new(options, compile.result_binding)
}

/// The query document of `case` as JSON bytes, and the request it is compiled with (CS-2.13,
/// CS-2.18), or why the case cannot be compiled.
pub(crate) fn query_and_request(case: &Case) -> Result<(Vec<u8>, CompileRequest), String> {
    let query = case
        .query
        .as_ref()
        .ok_or_else(|| "this outcome requires `query`".to_owned())?;
    let query =
        serde_json::to_vec(query).map_err(|error| format!("the query is not JSON: {error}"))?;
    Ok((query, case_request(case)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::case_file::parse_case;

    fn case(top: &str, expect: &str) -> Case {
        let text = format!(
            "id: cs-unit-001\nrules: [CS-2.18]\nmodel: slice\nsecurity_context: auditor.json\n\
             query: {{contract: menura.query}}\n{top}expect: {{outcome: error, error: E2-01{expect}}}\n"
        );
        parse_case(&text).unwrap()
    }

    #[test]
    fn cs_2_18_every_option_keeps_its_default_without_compile_options() {
        assert_eq!(case_request(&case("", "")), CompileRequest::default());
    }

    #[test]
    fn cs_2_18_the_actor_is_passed_to_compile() {
        let request = case_request(&case("compile_options: {actor: agent-7}\n", ""));
        assert_eq!(request.options.actor.as_deref(), Some("agent-7"));
        assert!(!request.options.audit);
    }

    #[test]
    fn cs_2_18_the_result_binding_is_passed_to_compile() {
        let request = case_request(&case("compile_options: {result_binding: json}\n", ""));
        assert_eq!(request.result_binding, menura_core::ResultBinding::Json);
        assert_eq!(request.options, CompileOptions::default());
        let sql = case_request(&case("compile_options: {result_binding: sql}\n", ""));
        assert_eq!(sql, CompileRequest::default());
    }

    #[test]
    fn cs_2_18_rejects_an_unknown_result_binding() {
        let text = "id: cs-unit-001\nrules: [CS-2.18]\nmodel: slice\nsecurity_context: a.json\n\
             query: {contract: menura.query}\ncompile_options: {result_binding: xml}\n\
             expect: {outcome: error, error: E2-01}\n";
        assert!(parse_case(text).is_err());
    }

    #[test]
    fn cs_2_13_an_audit_expectation_compiles_with_audit() {
        assert!(case_request(&case("", ", audit: a.json")).options.audit);
    }

    #[test]
    fn cs_2_16_explain_runs_with_audit_and_the_case_options() {
        let compile = case_request(&case(
            "compile_options: {actor: agent-7, result_binding: json}\n",
            "",
        ));
        let explain = explain_case_request(&compile);
        assert!(explain.options.audit);
        assert_eq!(explain.options.actor.as_deref(), Some("agent-7"));
        assert_eq!(explain.result_binding, menura_core::ResultBinding::Json);
    }
}
