//! The versions of the roadmap (`spec/07-roadmap.md`) that an expected-failure entry may name in
//! `fixed_in` (OSS-2.4).

use std::collections::BTreeSet;

/// The headings of the roadmap sections whose tables give one row per version: 7.1, up to
/// 1.0.0, and 7.2, after it.
const VERSION_SECTIONS: [&str; 2] = ["## 7.1 ", "## 7.2 "];

/// The versions that have their own row in the version tables of `roadmap_text`, the text of
/// `spec/07-roadmap.md`.
///
/// A row is a table line of section 7.1 or 7.2 whose first cell, without bold markers, is a
/// `MAJOR.MINOR.PATCH` version; a range such as `1.x` is no version.
#[must_use]
pub(super) fn roadmap_versions(roadmap_text: &str) -> BTreeSet<String> {
    let mut versions = BTreeSet::new();
    let mut in_version_section = false;
    for line in roadmap_text.lines() {
        if line.starts_with("## ") {
            in_version_section = VERSION_SECTIONS
                .iter()
                .any(|heading| line.starts_with(heading));
        } else if in_version_section
            && let Some(version) = first_cell(line).filter(|cell| is_version(cell))
        {
            versions.insert(version.to_owned());
        }
    }
    versions
}

/// Whether `text` is a `MAJOR.MINOR.PATCH` version: three numbers separated by dots, each `0`
/// or digits without a leading zero.
#[must_use]
pub(super) fn is_version(text: &str) -> bool {
    let parts: Vec<&str> = text.split('.').collect();
    parts.len() == 3 && parts.iter().all(|part| is_version_number(part))
}

fn is_version_number(part: &str) -> bool {
    !part.is_empty()
        && part.bytes().all(|byte| byte.is_ascii_digit())
        && (part == "0" || !part.starts_with('0'))
}

/// The first cell of a table line, without surrounding spaces and bold markers.
fn first_cell(line: &str) -> Option<&str> {
    let cell = line.strip_prefix('|')?.split('|').next()?.trim();
    Some(
        cell.strip_prefix("**")
            .and_then(|inner| inner.strip_suffix("**"))
            .unwrap_or(cell),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROADMAP: &str = "## 7.1 Path to the MVP\n\n| Version | Content |\n|---|---|\n\
                           | 0.7.0 | Lineage |\n| **1.0.0** | **MVP.** |\n\n\
                           ## 7.1a Gates\n\n| Gate | Criterion |\n|---|---|\n| 9.9.9 | not a row |\n\n\
                           ## 7.2 After the MVP\n\n| Version | Date | Content |\n|---|---|---|\n\
                           | 1.8.0 | 2027-03-31 | Layer 2 |\n| 1.x | — | Native adoption |\n\n\
                           ## 7.3 Capability scope\n\n| 2.0.0 | not a row |\n";

    #[test]
    fn oss_2_4_reads_the_version_rows_of_sections_7_1_and_7_2() {
        let versions = roadmap_versions(ROADMAP);
        let expected: BTreeSet<String> = ["0.7.0", "1.0.0", "1.8.0"]
            .into_iter()
            .map(str::to_owned)
            .collect();
        assert_eq!(versions, expected);
    }

    #[test]
    fn oss_2_4_a_version_is_major_minor_patch() {
        assert!(is_version("1.8.0"));
        assert!(is_version("0.10.0"));
        assert!(!is_version("1.x"));
        assert!(!is_version("1.8"));
        assert!(!is_version("1.8.0.1"));
        assert!(!is_version("01.8.0"));
        assert!(!is_version("1..0"));
        assert!(!is_version("v1.8.0"));
    }

    #[test]
    fn oss_2_4_the_repository_roadmap_has_rows_after_the_mvp() {
        let text = include_str!("../../../../spec/07-roadmap.md");
        let versions = roadmap_versions(text);
        for version in ["0.7.0", "1.0.0", "1.6.0", "1.7.0", "1.8.0"] {
            assert!(versions.contains(version), "{version} has no row");
        }
        assert!(!versions.contains("1.x"));
    }
}
