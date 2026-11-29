//! The two vendored Apache Ossie suites and the discovery of their cases (CS-3.1, CS-4.4).

use std::path::{Path, PathBuf};

use crate::case::RuleId;
use crate::error::{RunnerError, RunnerErrorKind};
use crate::fixture::read_text;
use crate::ossie::script_cases::{CaseReading, read_script};
use crate::runner::list_directory;

/// A vendored Apache Ossie suite.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Suite {
    /// `compliance/wide_table`: the Layer 3 wide-table query interface (CS-4.4).
    WideTable,
    /// `compliance/query`: the Layer 2 relational query interface (CS-4.6).
    Query,
}

impl Suite {
    /// Every suite, in the order the runner reports them.
    pub const ALL: [Self; 2] = [Self::WideTable, Self::Query];

    /// The folder of the suite under `conformance/ossie/`, as named upstream.
    #[must_use]
    pub fn folder_name(self) -> &'static str {
        match self {
            Self::WideTable => "wide_table",
            Self::Query => "query",
        }
    }

    /// Whether the suite blocks the build (OSS-2.3): from 0.7.0 the Layer 3 suite does
    /// (OSS-2.4b), and the Layer 2 suite does not until the coverage it tests is implemented.
    #[must_use]
    pub fn blocks(self) -> bool {
        match self {
            Self::WideTable => true,
            Self::Query => false,
        }
    }

    /// The rule IDs a case of this suite is reported under (CS-4.3): the rule that says how the
    /// runner runs it, and OSS-2.3, which requires the suites to pass.
    #[must_use]
    pub fn rules(self) -> Vec<RuleId> {
        let running_rule = match self {
            Self::WideTable => "CS-4.4",
            Self::Query => "CS-4.6",
        };
        vec![RuleId::new(running_rule), RuleId::new("OSS-2.3")]
    }
}

/// One case of a vendored suite: a case of a script `<suite>/<script>.ost`.
#[derive(Debug, Clone, PartialEq)]
pub struct OssieCase {
    /// The suite the case belongs to.
    pub suite: Suite,
    /// The name of the script, without `.ost`, such as `a01_shared_dimension`.
    pub script: String,
    /// The folder of the suite, `conformance/ossie/<suite>/`.
    pub suite_directory: PathBuf,
    /// The case as read from its script, with its case id.
    pub reading: CaseReading,
}

impl OssieCase {
    /// The identity of the case (CS-4.4), its key in `expected-failures.yaml` (OSS-2.4) and in
    /// the report: `<suite>/<script>`, or `<suite>/<script>#<case id>` in a script with several
    /// cases.
    #[must_use]
    pub fn key(&self) -> String {
        let base = format!("{}/{}", self.suite.folder_name(), self.script);
        match &self.reading.id {
            Some(id) => format!("{base}#{id}"),
            None => base,
        }
    }

    /// The path of the script that holds the case.
    #[must_use]
    pub fn script_path(&self) -> PathBuf {
        self.suite_directory.join(format!("{}.ost", self.script))
    }
}

/// Every case of every suite under `ossie_directory`: suites in [`Suite::ALL`] order, scripts
/// sorted by name, and the cases of a script in script order.
///
/// # Errors
///
/// Returns a [`RunnerError`] when a suite folder or a script cannot be read, or a script name is
/// not UTF-8. A script that cannot be read as CS-4.4 says still gives its cases, each with the
/// reason.
pub fn discover_cases(ossie_directory: &Path) -> Result<Vec<OssieCase>, RunnerError> {
    let mut cases = Vec::new();
    for suite in Suite::ALL {
        let suite_directory = ossie_directory.join(suite.folder_name());
        for path in list_directory(&suite_directory)? {
            if !path.is_file() || path.extension().is_none_or(|extension| extension != "ost") {
                continue;
            }
            let script = script_name(&path)?;
            for reading in read_script(&read_text(&path)?) {
                cases.push(OssieCase {
                    suite,
                    script: script.clone(),
                    suite_directory: suite_directory.clone(),
                    reading,
                });
            }
        }
    }
    Ok(cases)
}

fn script_name(path: &Path) -> Result<String, RunnerError> {
    path.file_stem()
        .and_then(|name| name.to_str())
        .map(str::to_owned)
        .ok_or_else(|| {
            RunnerError::new(
                RunnerErrorKind::Malformed("the script name is not UTF-8".to_owned()),
                path,
            )
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn case(id: Option<&str>) -> OssieCase {
        OssieCase {
            suite: Suite::Query,
            script: "b08_many_to_many_chasm_trap".to_owned(),
            suite_directory: PathBuf::from("ossie/query"),
            reading: CaseReading {
                id: id.map(str::to_owned),
                case: Err("unread".to_owned()),
            },
        }
    }

    #[test]
    fn oss_2_4b_only_the_layer_3_suite_blocks() {
        assert!(Suite::WideTable.blocks());
        assert!(!Suite::Query.blocks());
    }

    #[test]
    fn cs_4_4_the_identity_of_a_case_names_the_suite_the_script_and_the_case_id() {
        assert_eq!(case(None).key(), "query/b08_many_to_many_chasm_trap");
        assert_eq!(
            case(Some("B8a")).key(),
            "query/b08_many_to_many_chasm_trap#B8a"
        );
        assert_eq!(
            case(None).script_path(),
            Path::new("ossie/query/b08_many_to_many_chasm_trap.ost")
        );
    }
}
