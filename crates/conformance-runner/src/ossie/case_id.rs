//! The case id of a case in a script with several cases (CS-4.4, "Case identity"): the comment
//! line `# <case id>. <title>` that directly follows a separator line `# ---…`.

/// The case ids that the comment lines `lines` introduce, in order.
pub(crate) fn case_ids(lines: &[String]) -> Vec<String> {
    lines
        .windows(2)
        .filter(|pair| is_separator(&pair[0]))
        .filter_map(|pair| case_id(&pair[1]))
        .collect()
}

/// Whether `line` is `#`, a space, and only `-` characters.
fn is_separator(line: &str) -> bool {
    line.strip_prefix("# ")
        .is_some_and(|rest| !rest.is_empty() && rest.chars().all(|character| character == '-'))
}

/// The case id of the line `# <case id>. <title>`, where the case id is a letter, one or more
/// digits and any lowercase letters, as written.
fn case_id(line: &str) -> Option<String> {
    let rest = line.strip_prefix("# ")?;
    let (id, _title) = rest.split_once(". ")?;
    let mut characters = id.chars();
    let letter = characters.next()?;
    let tail: String = characters.collect();
    let digits = tail
        .find(|character: char| !character.is_ascii_digit())
        .unwrap_or(tail.len());
    let valid = letter.is_ascii_alphabetic()
        && digits > 0
        && tail[digits..]
            .chars()
            .all(|character| character.is_ascii_lowercase());
    valid.then(|| id.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(text: &str) -> Vec<String> {
        text.lines().map(str::to_owned).collect()
    }

    #[test]
    fn cs_4_4_a_case_id_follows_a_separator_line() {
        let text = "# ====\n# Query compliance case B8\n# ----------\n# B8a. Two facts\n# Question: x\n# ----------";
        assert_eq!(case_ids(&lines(text)), ["B8a"]);
        assert_eq!(case_ids(&lines("# ---\n# a04. A filter")), ["a04"]);
    }

    #[test]
    fn cs_4_4_a_group_comment_or_a_line_away_from_a_separator_is_no_case_id() {
        assert!(case_ids(&lines("# ---\n# B9-B13. A group")).is_empty());
        assert!(case_ids(&lines("# ---\n#\n# B9. Title")).is_empty());
        assert!(case_ids(&lines("# ===\n# B9. Title")).is_empty());
        assert!(case_ids(&lines("# ---\n# B. Title")).is_empty());
        assert!(case_ids(&lines("# ---\n# B9A. Title")).is_empty());
    }
}
