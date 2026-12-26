"""Rule coverage check (spec/09-continuous-integration.md CI-1 `rule-coverage`, rule T1).

Reads the rule IDs of `spec/INDEX.md` and lists every behavioral rule ID that no conformance
case cites in its `rules`, and every process rule ID that no CI workflow and no item of the
`review-pr` skill cites (spec/README.md Conventions). A citation of an item `X.n` also covers
rule `X`, but never a rule with a letter suffix such as `X.na`. A citation of `X.na` covers
`X.na` and, like `X.n`, rule `X`, but never its sibling `X.n`.

The behavioral, process and backlog prefixes are read from the lists of `spec/README.md`
Conventions, never from a copy of this script (CS-2.6d). A rule ID of any specification file, in
the coverage scope or not, whose prefix is in neither list fails the check.

Apart from those, the check fails only for uncovered rule IDs defined in a file of the coverage scope,
`spec/coverage-scope.txt` (CS-2.6); every other finding is reported only. A scope entry is a path
from the repository root (`spec/08-conformance-suite.md`), which puts every rule ID of that file in
scope, or a path followed by rule IDs separated by whitespace, which puts only those rules in scope.
An entry that names no file of `spec/INDEX.md`, or a rule ID that the index does not define in that
file, fails the check, so a mistyped entry can never hide a rule.

A behavioral rule is also covered by a test function whose name starts with the rule ID in lower
case, `-` and `.` written `_` (CS-2.6a): a Rust `fn` under `#[test]`, or a Python `def test_…` in a
`test_*.py` file, read after its `test_` prefix. A process rule is never covered by a test. A rule
listed in `spec/coverage-exempt.txt` with a reason is covered (CS-2.6b); a listed ID that the index
does not define, or a line without a reason, fails the check.

Gate of the 1.8.0 coverage rules (CS-2.6h). Once `spec/review-only.txt` exists:

- a process rule is covered only by a row of CI-1 or CI-2 whose `Enforces` column names it, when
  every job of its check has the declaration line `# enforces: …` listing the same items, a range
  counting each rule ID of it that `spec/INDEX.md` defines; or by a line of `spec/review-only.txt`,
  `<rule ID> <checker> <reason>`, whose checker is `review-pr` (an item of the skill must name the
  rule ID), `maintainer` or `specification-session` (CS-2.6c). A process rule listed in
  `spec/coverage-exempt.txt` fails, and is not covered by that line;
- each line of `spec/coverage-exempt.txt` is written `<rule ID> "<clause>" <reason>`, and fails when
  the clause is not found, word for word, in the text of the rule in its file; or, for a rule
  specified before its implementation, `<rule ID> deferred to <version> (#<issue>): <reason>`, and
  fails when its version is not later, by SemVer precedence, than the `version` of
  `[workspace.package]` in `Cargo.toml` (CS-2.6f).

Before the file exists, the rules above it apply unchanged, and the findings of CS-2.6c and CS-2.6f
are reported, never failing. Both ways, the number of process rules covered by CI and by review,
per checker, is reported.

Usage: python3 scripts/ci/check_rule_coverage.py [repository-root]
Requires PyYAML.
"""
import pathlib
import re
import sys
import tomllib

import yaml

# `python3 -I` leaves the script's directory off the import path; the catalogue check, which reads
# the rows of CI-1 and CI-2 and the declaration lines of the workflows, is its neighbor (CI-3.5: both
# copies come from the same commit).
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))

import check_catalogue  # noqa: E402

# CS-2.6d: the label that opens each prefix list of spec/README.md Conventions, in the order a
# rule is classified. The list is the parenthesis that follows its label.
CLASS_LISTS = (("behavioral", "**Behavioral rules**"), ("process", "**Process rules**"), ("backlog", "Backlog items"))
LIST_TOKEN = re.compile(r"`([^`]+)`")
# A range written between two code spans, `E0A`…`E0H`, is read as the one token `E0A…E0H`.
SPLIT_RANGE = re.compile(r"`([^`]+)`\s*(?:…|\.\.\.)\s*`([^`]+)`")
# Prefix forms: `E0…E6` (a range of stages), `E0A…E0H` (a range of sub-stages), `E0` (a stage and
# its sub-stages, `E0A`), `E0A` (a sub-stage), `OSS-2` (an area with one number), `STG` (an area)
# and `P` (a letter followed directly by a number).
PREFIX_RANGE = re.compile(r"([A-Z]+)(\d+)(?:…|\.\.\.)\1?(\d+)")
SUB_STAGE_RANGE = re.compile(r"([A-Z]+\d)([A-Z])(?:…|\.\.\.)(?:\1)?([A-Z])")
STAGE_PREFIX = re.compile(r"[A-Z]+\d")
SUB_STAGE_PREFIX = re.compile(r"[A-Z]+\d[A-Z]")
NUMBERED_AREA_PREFIX = re.compile(r"[A-Z]+-\d+")
AREA_PREFIX = re.compile(r"[A-Z]{2,}")
LETTER_PREFIX = re.compile(r"[A-Z]")

# CS-2.6h: the file whose existence binds CS-2.6c and CS-2.6f.
GATE_FILE = pathlib.Path("spec") / "review-only.txt"
REVIEW_CHECKERS = ("review-pr", "maintainer", "specification-session")
REVIEW_SKILL_CHECKER = "review-pr"
# CS-2.6f: `<rule ID> "<clause>" <reason>`.
EXEMPTION_LINE = re.compile(r'^(\S+)\s+"([^"]+)"\s+(\S.*)$')
# CS-2.6f: the line of a rule specified before its implementation, and the version it names.
DEFERRAL_LINE = re.compile(r"^(\S+) deferred to (\S+) \(#\d+\): \S.*$")
VERSION = re.compile(r"^(\d+)\.(\d+)\.(\d+)(?:-([0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*))?$")
FORM_PROBLEM = (
    'the line is not written <rule ID> "<clause>" <reason> '
    "or <rule ID> deferred to <version> (#<issue>): <reason>"
)
CARGO_MANIFEST = "Cargo.toml"
INDEX_LINE = re.compile(r"^\|\s*\[([^\]]+)\]\([^)]*\)\s*\|\s*(\d+)\s*\|\s*rule\s*\|\s*([^|\s]+)\s*\|\s*$")
DECLARED_RANGE = re.compile(r"^([A-Z]{1,4})(\d+)([a-z]?)–(?:\1)?(\d+)([a-z]?)$")
INDEX_RULE = re.compile(r"^\|\s*\[([^\]]+)\]\([^)]*\)\s*\|[^|]*\|\s*rule\s*\|\s*([^|\s]+)\s*\|\s*$")
INDEX_ROOT = "spec/"
RULE_TOKEN = re.compile(
    r"\b(?:[A-Z]{1,4}\d+(?:\.\d+)*[a-z]?|[A-Z]{1,4}\d?[A-Z]?-\d+(?:\.\d+)*[a-z]?)\b"
)
RANGE_TOKEN = re.compile(r"\b([A-Z]{1,4})(\d+)([a-z]?)\s*[–-]\s*(?:\1)?(\d+)([a-z]?)\b")
SUFFIX = re.compile(r"(?<=\d)[a-z]$")

# CS-2.6a: the test name of a rule, e.g. `mig_3_2a_reads_x` or `e0a_1_2_reads_x`.
TEST_NAME_RULE = re.compile(r"^([a-z]+\d?[a-z]?)((?:_\d+)+)([a-z]?)(?=_|$)")
RUST_TEST = re.compile(
    r"#\[test\](?:\s*#\[[^\]]*\])*\s*(?:pub(?:\([^)]*\))?\s+)?(?:async\s+)?fn\s+(\w+)"
)
PYTHON_TEST = re.compile(r"^\s*(?:async\s+)?def\s+(\w+)", re.MULTILINE)
PYTHON_TEST_PREFIX = "test_"
SKIPPED_DIRECTORIES = {"target", "node_modules", "__pycache__"}


def index_rules(index_text):
    """`(file, rule)` pairs of `spec/INDEX.md`, in file order, without repeated rule IDs.

    `file` is the path from the repository root of the file that defines the rule.
    """
    rules = []
    seen = set()
    for line in index_text.splitlines():
        match = INDEX_RULE.match(line)
        if match and match.group(2) not in seen:
            seen.add(match.group(2))
            rules.append((INDEX_ROOT + match.group(1), match.group(2)))
    return rules


def scope_files(scope_text):
    """The entries of `spec/coverage-scope.txt` as `(path, rule_ids)` pairs, in file order.

    One entry per line; `#` lines and blanks are ignored. `rule_ids` is `None` for a whole-file
    entry, and the tuple of listed rule IDs for a rule-level entry.
    """
    entries = []
    for line in scope_text.splitlines():
        fields = line.split()
        if fields and not fields[0].startswith("#"):
            entries.append((fields[0], tuple(fields[1:]) or None))
    return entries


def unknown_scope_files(scope, rules):
    """Paths of scope entries that name no file of the index, in scope order."""
    indexed = {file for file, _ in rules}
    return [path for path, _ in scope if path not in indexed]


def unknown_scope_rules(scope, rules):
    """`(path, rule)` pairs of rule-level entries whose rule the index does not define in `path`.

    Only entries whose path is a file of the index are checked; an unknown path is reported by
    `unknown_scope_files` alone.
    """
    defined = set(rules)
    indexed = {file for file, _ in rules}
    return [
        (path, rule)
        for path, rule_ids in scope
        if path in indexed
        for rule in rule_ids or ()
        if (path, rule) not in defined
    ]


def scope_rules(scope, rules):
    """The rule IDs in the coverage scope: every rule of whole-file entries, and listed rules."""
    whole_files = {path for path, rule_ids in scope if rule_ids is None}
    listed = {(path, rule) for path, rule_ids in scope for rule in rule_ids or ()}
    return {rule for file, rule in rules if file in whole_files or (file, rule) in listed}


class RuleClassError(Exception):
    """spec/README.md has no prefix list of a class, or a list holds a token that is no prefix."""


def read_rule_classes(readme_text):
    """The prefix patterns of each class of spec/README.md Conventions (CS-2.6d).

    Returns `(class, patterns)` pairs in CLASS_LISTS order. Raises RuleClassError when a list is
    missing or empty, or holds a token that is no prefix form.
    """
    classes = []
    for kind, label in CLASS_LISTS:
        start = readme_text.find(label)
        text = list_text(readme_text, start + len(label)) if start >= 0 else None
        tokens = LIST_TOKEN.findall(SPLIT_RANGE.sub(r"`\1…\2`", text)) if text is not None else []
        if not tokens:
            raise RuleClassError(f"spec/README.md has no list of {kind} prefixes after `{label}`")
        classes.append((kind, tuple(pattern for token in tokens for pattern in prefix_patterns(token))))
    return tuple(classes)


def list_text(text, start):
    """The text inside the first parenthesis at or after `start`, nested parentheses included, or
    None when it does not close."""
    opening = text.find("(", start)
    depth = 0
    for index in range(max(opening, 0), len(text) if opening >= 0 else 0):
        depth += {"(": 1, ")": -1}.get(text[index], 0)
        if depth == 0:
            return text[opening + 1:index]
    return None


def prefix_patterns(token):
    """The patterns of one token of a prefix list; a range such as `E0…E6` or `E0A…E0H` gives one
    per stage or sub-stage."""
    match = PREFIX_RANGE.fullmatch(token)
    if match:
        letters, first, last = match.groups()
        return [prefix_pattern(f"{letters}{number}") for number in range(int(first), int(last) + 1)]
    match = SUB_STAGE_RANGE.fullmatch(token)
    if match:
        stage, first, last = match.groups()
        return [prefix_pattern(f"{stage}{chr(letter)}") for letter in range(ord(first), ord(last) + 1)]
    return [prefix_pattern(token)]


def prefix_pattern(token):
    """The pattern of the rule IDs a prefix names, by the forms of PREFIX_RANGE's comment."""
    escaped = re.escape(token)
    if STAGE_PREFIX.fullmatch(token):
        return re.compile(rf"^{escaped}[A-Z]?-")
    if SUB_STAGE_PREFIX.fullmatch(token):
        return re.compile(rf"^{escaped}-")
    if NUMBERED_AREA_PREFIX.fullmatch(token):
        return re.compile(rf"^{escaped}[a-z]?(?:\.|$)")
    if AREA_PREFIX.fullmatch(token):
        return re.compile(rf"^{escaped}-")
    if LETTER_PREFIX.fullmatch(token):
        return re.compile(rf"^{escaped}\d")
    raise RuleClassError(f"spec/README.md: `{token}` is not a rule prefix")


def classify(rule, classes):
    """`behavioral`, `process`, `backlog` or `unclassified`, by the prefixes of `classes`."""
    for kind, patterns in classes:
        if any(pattern.match(rule) for pattern in patterns):
            return kind
    return "unclassified"


def cited_in_text(text):
    """Rule IDs cited in free text, with ranges such as `T1–T4` expanded."""
    cited = set(RULE_TOKEN.findall(text))
    for match in RANGE_TOKEN.findall(text):
        cited.update(expand_range(*match))
    return cited


def expand_range(prefix, first, first_suffix, last, last_suffix):
    """The rule IDs of a range such as `T1–T4`, `T1a–T1c` or `T1–T3a`.

    A range within one number runs over its letter suffixes. Otherwise it runs over the numbers,
    and each endpoint keeps its own suffix.
    """
    if first == last and first_suffix and last_suffix:
        letters = range(ord(first_suffix), ord(last_suffix) + 1)
        return {f"{prefix}{first}{chr(letter)}" for letter in letters}
    numbers = range(int(first), int(last) + 1)
    expanded = {f"{prefix}{number}" for number in numbers[1:-1]}
    expanded.add(f"{prefix}{first}{first_suffix}")
    expanded.add(f"{prefix}{last}{last_suffix}")
    return expanded


def cited_in_cases(case_texts):
    """Rule IDs listed under `rules` by the given case files."""
    cited = set()
    for text in case_texts:
        document = yaml.safe_load(text)
        if isinstance(document, dict) and isinstance(document.get("rules"), list):
            cited.update(str(rule) for rule in document["rules"])
    return cited


def is_covered(rule, cited):
    """Whether `rule`, or one of its items `rule.n` or `rule.na`, is cited.

    The letter suffix of a citation is dropped before matching items, so `X.na` covers `X` but
    never `X.n`.
    """
    return rule in cited or any(
        SUFFIX.sub("", citation).startswith(rule + ".") for citation in cited
    )


def rust_test_names(text):
    """Names of the `fn` items under `#[test]` in Rust source text."""
    return RUST_TEST.findall(text)


def python_test_names(text):
    """Names of the `test_` functions of a Python test file, without that prefix.

    A function whose name does not start with `test_` is not a test and is never returned.
    """
    return [
        name[len(PYTHON_TEST_PREFIX):]
        for name in PYTHON_TEST.findall(text)
        if name.startswith(PYTHON_TEST_PREFIX)
    ]


def rule_of_test_name(name):
    """The rule ID a test name starts with (CS-2.6a), or `None` when it starts with none.

    `arc_5_7_reads_x` gives `ARC-5.7`, `mig_3_2a_reads_x` gives `MIG-3.2a` and `e0a_1_2_reads_x`
    gives `E0A-1.2`. Whether the rule exists and is behavioral is decided by the caller.
    """
    match = TEST_NAME_RULE.match(name)
    if not match:
        return None
    head, numbers, suffix = match.groups()
    return f"{head.upper()}-{'.'.join(numbers.split('_')[1:])}{suffix}"


def cited_in_tests(test_names):
    """Rule IDs that the given test names start with (CS-2.6a)."""
    return {rule for rule in map(rule_of_test_name, test_names) if rule}


def exempt_rules(exempt_text):
    """The entries of `spec/coverage-exempt.txt` as `(rule, reason)` pairs, in file order.

    One entry per line; `#` lines and blanks are ignored. `reason` is empty when the line has none.
    """
    entries = []
    for line in exempt_text.splitlines():
        fields = line.split(maxsplit=1)
        if fields and not fields[0].startswith("#"):
            entries.append((fields[0], fields[1].strip() if len(fields) > 1 else ""))
    return entries


def invalid_exemptions(exempt, rules):
    """`(rule, problem)` pairs of exemptions the index does not define or that give no reason."""
    defined = {rule for _, rule in rules}
    problems = []
    for rule, reason in exempt:
        if rule not in defined:
            problems.append((rule, "spec/INDEX.md does not define it"))
        elif not reason:
            problems.append((rule, "the line gives no reason"))
    return problems


def coverage_counts(rules, classes, test_citations, exempt):
    """How many rule IDs a test covers (CS-2.6a), and how many an exemption covers (CS-2.6b)."""
    by_test = sum(1 for _, rule in rules if is_covered_by_test(rule, classes, test_citations))
    by_exemption = len({rule for _, rule in rules} & {rule for rule, _ in exempt})
    return by_test, by_exemption


def is_covered_by_test(rule, classes, test_citations):
    """Whether a test name covers `rule`: only a behavioral rule (CS-2.6a)."""
    return classify(rule, classes) == "behavioral" and is_covered(rule, test_citations)


def uncovered(rules, classes, case_citations, process_citations, test_citations=(), exempt=()):
    """The uncovered rule IDs of `(file, rule)` pairs, as `(kind, rule)` pairs in index order.

    A rule listed in `exempt` is covered (CS-2.6b); a behavioral rule is also covered by
    `test_citations` (CS-2.6a); a process rule never is. A rule of no class is always a finding,
    exempt or not (CS-2.6d).
    """
    test_citations = set(test_citations)
    exempted = {rule for rule, _ in exempt}
    findings = []
    for _, rule in rules:
        kind = classify(rule, classes)
        if kind == "unclassified":
            findings.append((kind, rule))
        elif rule in exempted:
            continue
        elif kind == "behavioral" and not (
            is_covered(rule, case_citations) or is_covered_by_test(rule, classes, test_citations)
        ):
            findings.append((kind, rule))
        elif kind == "process" and not is_covered(rule, process_citations):
            findings.append((kind, rule))
    return findings


def blocking(findings, rules, scope):
    """The findings that fail the check: those in the coverage scope (CS-2.6), and every rule of
    no class wherever it is defined (CS-2.6d)."""
    selected = scope_rules(scope, rules)
    return [(kind, rule) for kind, rule in findings if rule in selected or kind == "unclassified"]


def index_lines(index_text):
    """The `(file, line number)` where `spec/INDEX.md` places each rule ID, its first entry."""
    places = {}
    for line in index_text.splitlines():
        match = INDEX_LINE.match(line)
        if match and match.group(3) not in places:
            places[match.group(3)] = (INDEX_ROOT + match.group(1), int(match.group(2)))
    return places


def declared_rules(item, defined):
    """The rule IDs a declared item counts (CS-2.6c): a range such as `R8–R14` counts each rule
    ID of it that the index defines; any other item counts itself."""
    match = DECLARED_RANGE.match(item)
    return expand_range(*match.groups()) & defined if match else {item}


def ci_covered(enforces, workflows, defined):
    """The rule IDs covered by a CI check (CS-2.6c (a)): those of a row of CI-1 or CI-2 whose
    check has at least one job, every job of it declaring exactly the row's items."""
    pull_request_enforces, scheduled_enforces = enforces
    jobs = {}
    for workflow, job, _ in check_catalogue.expected_declarations(enforces, workflows):
        key = (workflow.runs_on_pull_requests, job.check if workflow.runs_on_pull_requests else workflow.name)
        jobs.setdefault(key, []).append(job)
    rows = [((True, check), items) for check, items in pull_request_enforces.items()]
    rows += [((False, name), items) for name, items in scheduled_enforces.items()]
    covered = set()
    for key, items in rows:
        if jobs.get(key) and all(job.declaration == items for job in jobs[key]):
            covered.update(rule for item in items for rule in declared_rules(item, defined))
    return covered


def review_entries(review_text):
    """The lines of `spec/review-only.txt` as `(rule, checker, reason)`, in file order; `#` lines
    and blanks are ignored, and a missing field is empty."""
    entries = []
    for line in review_text.splitlines():
        fields = line.split(maxsplit=2)
        if fields and not fields[0].startswith("#"):
            fields += [""] * (3 - len(fields))
            entries.append((fields[0], fields[1], fields[2].strip()))
    return entries


def review_problems(entries, rules, skill_citations):
    """`(rule, problem)` of each line of `spec/review-only.txt` that names a rule the index does
    not define, a checker that is not one of REVIEW_CHECKERS, no reason, or the checker
    `review-pr` when no item of the skill names the rule ID (CS-2.6c)."""
    defined = {rule for _, rule in rules}
    problems = []
    for rule, checker, reason in entries:
        if rule not in defined:
            problems.append((rule, "spec/INDEX.md does not define it"))
        elif checker not in REVIEW_CHECKERS:
            problems.append((rule, f"checker `{checker}` is none of {', '.join(REVIEW_CHECKERS)}"))
        elif not reason:
            problems.append((rule, "the line gives no reason"))
        elif checker == REVIEW_SKILL_CHECKER and rule not in skill_citations:
            problems.append((rule, "no item of the review-pr skill names it"))
    return problems


def review_covered(entries, problems):
    """`(rule, checker)` of each line of `spec/review-only.txt` without a problem (CS-2.6c (b))."""
    failing = {rule for rule, _ in problems}
    return {(rule, checker) for rule, checker, _ in entries if rule not in failing}


def exemption_problems(exempt_text, places, file_texts, workspace=None):
    """`(rule, problem)` of each line of `spec/coverage-exempt.txt` written neither `<rule ID>
    "<clause>" <reason>` nor `<rule ID> deferred to <version> (#<issue>): <reason>`, whose clause is
    not found word for word in the text of its rule, or whose deferral names a version not later
    than `workspace`, the version of the workspace (CS-2.6f). A rule the index does not place is
    left to `invalid_exemptions`."""
    problems = []
    for line in exempt_text.splitlines():
        fields = line.split(maxsplit=1)
        if not fields or fields[0].startswith("#"):
            continue
        deferral = DEFERRAL_LINE.match(line.strip())
        match = EXEMPTION_LINE.match(line.strip())
        if deferral and VERSION.match(deferral.group(2)):
            problems += deferral_problems(deferral.group(1), deferral.group(2), workspace)
        elif not match or deferral:
            problems.append((fields[0], FORM_PROBLEM))
        elif match.group(1) in places and not clause_found(match.group(2), match.group(1), places, file_texts):
            problems.append((match.group(1), f'the clause "{match.group(2)}" is not in the text of the rule'))
    return problems


def deferral_problems(rule, version, workspace):
    """The problem of a deferral of `rule` to `version` when the workspace is at `workspace`:
    none when `version` is later (CS-2.6f)."""
    if workspace is None or not VERSION.match(workspace):
        return [(rule, f"deferred, but the version of the workspace {CARGO_MANIFEST} cannot be read")]
    if later_version(version, workspace):
        return []
    return [(rule, f"deferred to {version}, which is not later than the workspace version {workspace}")]


def later_version(version, other):
    """Whether SemVer `version` has a higher precedence than `other` (SemVer 2.0.0, item 11)."""
    return precedence(version) > precedence(other)


def precedence(version):
    """A sort key of a SemVer version: its numbers, then a release above any of its pre-releases,
    then the pre-release identifiers, numeric ones below alphanumeric ones."""
    major, minor, patch, pre_release = VERSION.match(version).groups()
    if pre_release is None:
        return (int(major), int(minor), int(patch), 1, ())
    identifiers = tuple(
        (0, int(part), "") if part.isdigit() else (1, 0, part) for part in pre_release.split(".")
    )
    return (int(major), int(minor), int(patch), 0, identifiers)


def workspace_version(manifest_text):
    """The `version` of `[workspace.package]` of a `Cargo.toml` text, or None when it has none or
    is not valid TOML."""
    try:
        version = tomllib.loads(manifest_text).get("workspace", {}).get("package", {}).get("version")
    except tomllib.TOMLDecodeError:
        return None
    return version if isinstance(version, str) else None


def clause_found(clause, rule, places, file_texts):
    """Whether `clause`, its spaces collapsed, is part of the text of `rule` in its file."""
    file, number = places[rule]
    return " ".join(clause.split()) in rule_text(file_texts(file), number)


def rule_text(file_text, number):
    """The text of the rule that starts on line `number` of a specification file: that line and
    the indented lines that continue it, spaces collapsed."""
    lines = file_text.splitlines()[number - 1:]
    kept = lines[:1]
    for line in lines[1:]:
        if not line.strip() or not line[0].isspace():
            break
        kept.append(line)
    return " ".join(" ".join(kept).split())


def exempt_process_rules(exempt, classes):
    """The process rules listed in `spec/coverage-exempt.txt`, which CS-2.6c forbids."""
    return [rule for rule, _ in exempt if classify(rule, classes) == "process"]


def review_counts(process_rules, ci, review):
    """The number of process rules covered by CI, and by review per checker (CS-2.6c)."""
    by_checker = {checker: len({rule for rule, name in review if name == checker} & process_rules)
                  for checker in REVIEW_CHECKERS}
    return len(ci & process_rules), by_checker


def declared_coverage(root, rules, classes, exempt_text, review_text):
    """The coverage of process rules under CS-2.6c and the problems of CS-2.6c and CS-2.6f.

    Returns `(citations, exempt, problems, counts)`: the process citations of CI checks and of
    review, the exemptions without the process rules they may not list, the `(code, rule,
    problem)` findings, and the counts of `review_counts`.
    """
    defined = {rule for _, rule in rules}
    specification = (root / check_catalogue.SPECIFICATION).read_text(encoding="utf-8")
    workflows = check_catalogue.read_workflows(root / check_catalogue.WORKFLOWS)
    ci = ci_covered(check_catalogue.catalogue_enforces(specification), workflows, defined)
    skill = root / ".claude" / "skills" / "review-pr" / "SKILL.md"
    skill_citations = cited_in_text(skill.read_text(encoding="utf-8")) if skill.is_file() else set()
    entries = review_entries(review_text)
    review_failures = review_problems(entries, rules, skill_citations)
    review = review_covered(entries, review_failures)
    problems = [("CS-2.6c", rule, problem) for rule, problem in review_failures]
    exempt = exempt_rules(exempt_text)
    forbidden = exempt_process_rules(exempt, classes)
    problems += [("CS-2.6c", rule, "a process rule is listed in spec/coverage-exempt.txt") for rule in forbidden]
    index_text = (root / "spec" / "INDEX.md").read_text(encoding="utf-8")
    manifest = root / CARGO_MANIFEST
    workspace = workspace_version(manifest.read_text(encoding="utf-8")) if manifest.is_file() else None
    problems += [
        ("CS-2.6f", rule, problem)
        for rule, problem in exemption_problems(exempt_text, index_lines(index_text), file_reader(root), workspace)
    ]
    process_rules = {rule for rule in defined if classify(rule, classes) == "process"}
    citations = ci | {rule for rule, _ in review}
    kept = [(rule, reason) for rule, reason in exempt if rule not in forbidden]
    return citations, kept, problems, review_counts(process_rules, ci, review)


def file_reader(root):
    """A reader of the UTF-8 text of repository files by path, each read once."""
    texts = {}

    def read(path):
        if path not in texts:
            texts[path] = (root / path).read_text(encoding="utf-8")
        return texts[path]

    return read


def report_transition(findings, problems):
    """Before the gate of CS-2.6h: prints the findings of CS-2.6c and CS-2.6f as reports that
    never fail the check, then their number."""
    prefix = f"report (CS-2.6h, until {GATE_FILE} exists)"
    uncovered_process = [rule for kind, rule in findings if kind == "process"]
    for rule in uncovered_process:
        print(f"{prefix}: {rule}: process rule without a declared CI check or a line of {GATE_FILE} (CS-2.6c)")
    for code, rule, problem in problems:
        print(f"{prefix}: {rule}: {problem} ({code})")
    print(
        f"::notice title=rule-coverage::CS-2.6h: {len(uncovered_process)} process rules uncovered under "
        f"CS-2.6c and {len(problems)} other findings of CS-2.6c and CS-2.6f reported, none failing "
        f"until {GATE_FILE} exists"
    )


def report_problems(problems):
    """From the gate of CS-2.6h: prints the findings of CS-2.6c and CS-2.6f, which fail."""
    for code, rule, problem in problems:
        print(f"::error title=rule-coverage::{code}: {rule}: {problem}")


def report_counts(counts):
    """Prints the number of process rules covered by CI, and by review per checker (CS-2.6c)."""
    ci, by_checker = counts
    review = ", ".join(f"{count} by {checker}" for checker, count in by_checker.items())
    print(f"::notice title=rule-coverage::CS-2.6c: {ci} process rules covered by CI, {sum(by_checker.values())} by review ({review})")


def read_texts(paths):
    """The UTF-8 text of each path, sorted by path."""
    return [path.read_text(encoding="utf-8") for path in sorted(paths)]


def report(findings, blocking):
    """Prints one line per finding, marking those that fail the check."""
    for kind, rule in findings:
        marker = "error" if (kind, rule) in blocking else "report"
        if kind == "unclassified":
            print(f"{marker}: {rule}: prefix is neither behavioral nor process")
        else:
            what = "conformance case" if kind == "behavioral" else "CI check or review item"
            print(f"{marker}: {rule}: {kind} rule without a {what}")


def citations(root):
    """Rule IDs cited by the conformance cases, and by the CI workflows and review items."""
    case_citations = cited_in_cases(read_texts((root / "conformance" / "cases").glob("*/*.yaml")))
    process_sources = list((root / ".github" / "workflows").glob("*.yml"))
    process_sources.append(root / ".claude" / "skills" / "review-pr" / "SKILL.md")
    process_citations = set()
    for text in read_texts(path for path in process_sources if path.is_file()):
        process_citations |= cited_in_text(text)
    return case_citations, process_citations


def is_skipped(directory):
    """Whether a directory holds build output or is hidden."""
    return directory in SKIPPED_DIRECTORIES or directory.startswith(".")


def repository_files(root, pattern):
    """Files of the repository matching `pattern`, outside build output and hidden directories."""
    return [
        path
        for path in root.rglob(pattern)
        if not any(is_skipped(part) for part in path.relative_to(root).parts[:-1])
    ]


def test_citations(root):
    """Rule IDs that the Rust and Python test functions of the repository start with (CS-2.6a)."""
    names = []
    for text in read_texts(repository_files(root, "*.rs")):
        names.extend(rust_test_names(text))
    for text in read_texts(repository_files(root, "test_*.py")):
        names.extend(python_test_names(text))
    return cited_in_tests(names)


def report_input_errors(scope, rules, exempt):
    """Prints the scope entries the index does not resolve (CS-2.6) and the invalid exemptions
    (CS-2.6b); returns whether there is any."""
    unknown_files = unknown_scope_files(scope, rules)
    for path in unknown_files:
        print(f"::error title=rule-coverage::CS-2.6: scope entry `{path}` names no file of spec/INDEX.md")
    unknown_rules = unknown_scope_rules(scope, rules)
    for path, rule in unknown_rules:
        print(
            f"::error title=rule-coverage::CS-2.6: scope entry `{path}` lists `{rule}`, "
            "which spec/INDEX.md does not define in that file"
        )
    exemptions = invalid_exemptions(exempt, rules)
    for rule, problem in exemptions:
        print(f"::error title=rule-coverage::CS-2.6b: exemption `{rule}`: {problem}")
    return bool(unknown_files or unknown_rules or exemptions)


def main():
    root = pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else ".")
    rules = index_rules((root / "spec" / "INDEX.md").read_text(encoding="utf-8"))
    try:
        classes = read_rule_classes((root / "spec" / "README.md").read_text(encoding="utf-8"))
    except RuleClassError as error:
        print(f"::error title=rule-coverage::CS-2.6d: {error}")
        sys.exit(1)
    scope = scope_files((root / "spec" / "coverage-scope.txt").read_text(encoding="utf-8"))
    exempt_path = root / "spec" / "coverage-exempt.txt"
    exempt_text = exempt_path.read_text(encoding="utf-8") if exempt_path.is_file() else ""
    exempt = exempt_rules(exempt_text)
    gated = (root / GATE_FILE).is_file()
    review_text = (root / GATE_FILE).read_text(encoding="utf-8") if gated else ""
    tests = test_citations(root)
    case_citations, process_citations = citations(root)
    try:
        declared, declared_exempt, problems, counts = declared_coverage(root, rules, classes, exempt_text, review_text)
    except (check_catalogue.CatalogueError, OSError) as error:
        print(f"::{'error' if gated else 'notice'} title=rule-coverage::CS-2.6c: {error}")
        if gated:
            sys.exit(1)
        declared, declared_exempt, problems, counts = set(), exempt, [], (0, dict.fromkeys(REVIEW_CHECKERS, 0))
    declared_findings = uncovered(rules, classes, case_citations, declared, tests, declared_exempt)
    if gated:
        exempt = declared_exempt
        findings = declared_findings
    else:
        findings = uncovered(rules, classes, case_citations, process_citations, tests, exempt)
    failing = blocking(findings, rules, scope)
    report(findings, set(failing))
    if gated:
        report_problems(problems)
    else:
        report_transition(declared_findings, problems)
    report_counts(counts)
    input_errors = report_input_errors(scope, rules, exempt)
    by_test, by_exemption = coverage_counts(rules, classes, tests, exempt)
    print(
        f"::notice title=rule-coverage::{by_test} rule IDs covered by tests (CS-2.6a), "
        f"{by_exemption} by exemption (CS-2.6b)"
    )
    level = "error" if failing else "notice"
    print(
        f"::{level} title=rule-coverage::{len(findings)} of {len(rules)} rule IDs uncovered; "
        f"{len(failing)} failing the check ({len(scope)} scope entries, "
        f"{len(scope_rules(scope, rules))} rule IDs)"
    )
    gate_failures = problems if gated else []
    sys.exit(1 if failing or input_errors or gate_failures else 0)


if __name__ == "__main__":
    main()
