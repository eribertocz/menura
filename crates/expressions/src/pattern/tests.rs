use super::check_pattern;

fn assert_accepted(patterns: &[&str]) {
    for pattern in patterns {
        assert_eq!(
            check_pattern(pattern),
            Ok(()),
            "{pattern:?} must be accepted"
        );
    }
}

fn assert_refused(patterns: &[&str]) {
    for pattern in patterns {
        assert!(
            check_pattern(pattern).is_err(),
            "{pattern:?} must be refused"
        );
    }
}

#[test]
fn e0f_12_4_accepts_the_re2_syntax() {
    assert_accepted(&[
        "",
        "b",
        "^[0-9]+$",
        "a.b",
        "(?s)a.b",
        "(?m)^b",
        "(?i)é",
        "(?i-s:a.b)",
        "(?-i)a",
        "(?U)a+",
        "(?)a",
        "(?:)",
        "()",
        "(|)",
        "a|",
        "a*?b+?c??d{2}?e{2,}?f{2,3}?",
        "^*",
        "\\b*",
        "a*(?i)*",
        "(?P<name>a)(?P<1a>b)",
        "[]a]",
        "[^]a]",
        "[a-]",
        "[-a]",
        "[a-b-c]",
        "[\\d-z]",
        "[[:alpha:]][[:^space:]]",
        "[\\p{Greek}\\PL]",
        "\\pL\\p{Lu}\\p{^Greek}\\P{Any}\\p{Nag_Mundari}",
        "\\d\\s\\w\\D\\S\\W\\A\\z\\B",
        "\\012\\12\\123\\x41\\x{10FFFF}\\x{0041}",
        "\\a\\f\\t\\n\\r\\v\\.\\_\\-\\{",
        "a{,3}",
        "a{",
        "a{x}",
        "a{02}",
        "a{1000000000}",
        "a{1000}",
        "(a{2}){500}",
        "}",
        "]",
    ]);
}

#[test]
fn e0f_12_4_refuses_the_groups_and_repetitions_re2_rejects() {
    assert_refused(&[
        "(",
        ")",
        "a)",
        "*",
        "+a",
        "(*a)",
        "a|*b",
        "a**",
        "a*+",
        "a{2}{3}",
        "a{2}*",
        "a{1001}",
        "a{2,1}",
        "(a{2}){501}",
        "(a{2,}){501}",
        "(?=a)",
        "(?!a)",
        "(?<=a)",
        "(?<!a)",
        "(?x)a",
        "(?i-)a",
        "(?-)a",
        "(?--i)a",
        "(?P=name)",
        "(?P<>a)",
        "(?P<a-b>a)",
        "(?P<name",
    ]);
}

#[test]
fn e0f_12_4_refuses_the_escapes_re2_rejects() {
    assert_refused(&[
        "\\",
        "\\1",
        "\\8",
        "\\Z",
        "\\G",
        "\\u0041",
        "\\e",
        "\\cK",
        "\\é",
        "\\x4",
        "\\x{}",
        "\\x{110000}",
        "\\x{41",
        "\\p{Letter}",
        "\\p{greek}",
        "\\p{Cn}",
        "\\pX",
        "\\p",
        "\\p{Greek",
    ]);
}

#[test]
fn e0f_12_4_refuses_the_character_classes_re2_rejects() {
    assert_refused(&[
        "[]",
        "[^]",
        "[abc",
        "[z-a]",
        "[a-\\d]",
        "[\\b]",
        "[[:foo:]]",
    ]);
}

#[test]
fn e0f_12_4_refuses_the_named_group_form_an_engine_rejects() {
    assert_refused(&["(?<name>a)"]);
}

#[test]
fn e0f_12_4_refuses_u_0000() {
    assert_refused(&["a\0b", "[\0]"]);
}

#[test]
fn e0f_12_4_refuses_one_byte_escape() {
    assert_refused(&["\\C", "a\\C+"]);
}

#[test]
fn e0f_12_4_refuses_quoting() {
    assert_refused(&["\\Qa.b\\E", "\\Qa.b", "a\\E"]);
}

#[test]
fn e0f_12_4_refuses_word_boundaries_of_other_engines() {
    assert_refused(&["\\<a", "a\\>", "\\b{wb}", "[\\<]"]);
}

#[test]
fn e0f_12_4_refuses_a_nested_class() {
    assert_refused(&["[[a]]", "[a[]", "[[:alpha]", "[a-[]"]);
}

#[test]
fn e0f_12_4_refuses_set_operations_in_a_class() {
    assert_refused(&["[a&&b]", "[a--b]", "[a~~b]", "[!--]", "[a-&&]"]);
    assert_accepted(&["a&&b", "a--b", "[a&b]", "[a\\&\\&b]", "[a\\-\\-b]"]);
}
