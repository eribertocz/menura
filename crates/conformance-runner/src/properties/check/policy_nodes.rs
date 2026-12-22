//! T7: the row-policy nodes of the E4 output survive E5.
//!
//! The tools of the repository may depend only on `contracts` and `core` (ARC-5.3), so the
//! property reads the comparison through `core`: after E5 and before E6, `core` compares
//! every `Scan` of the E5 output with the policy chain E4 gave it, recognizing row-policy nodes
//! by their own node type (E4-6.11, E5-6.1), and reports a removed, changed or moved node as
//! `E_INTERNAL` naming stage `E5` (E5-6.2). A compilation that stops before E4 has no E4 output
//! and passes.

use crate::properties::check::Violation;
use crate::properties::check::compilation::Compiled;

/// The violation of T7 by the compilation `compiled`, if any.
#[must_use]
pub fn check_policy_nodes(compiled: &Compiled) -> Option<Violation> {
    match compiled {
        Compiled::Error { code, message }
            if code == "E_INTERNAL" && message.contains("stage E5") =>
        {
            Some(Violation {
                code: code.clone(),
                reason: "E5 removed, changed or moved a row-policy node (E5-6.1)".to_owned(),
            })
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn error(code: &str, message: &str) -> Compiled {
        Compiled::Error {
            code: code.to_owned(),
            message: message.to_owned(),
        }
    }

    #[test]
    fn t7_an_internal_error_of_e5_fails_and_others_pass() {
        let failed = error(
            "E_INTERNAL",
            "internal error of the compiler in stage E5: the policy chain differs",
        );
        assert!(check_policy_nodes(&failed).is_some());
        assert!(check_policy_nodes(&error("E_INTERNAL", "in stage E3: x")).is_none());
        assert!(check_policy_nodes(&error("EQRY-01", "stage E5")).is_none());
    }
}
