# 4. Apache Ossie conformance

## 4.1 Normative base

| Part | Normative source | Pinned at |
|---|---|---|
| Semantic model | Apache Ossie 0.1.1 | Tag `osi-0.1.1-rc1` of the Apache Ossie repository (`core-spec/osi-schema.json`, `core-spec/spec.md`) |
| Query interfaces (Layer 2 relational, Layer 3 wide-table), expression language, conformance suites | Apache Ossie development line | The tracked commit declared in every build (`producer.ossie_tracked_commit`); `d4a0393` until 1.5.0, `c964cb7` (`c964cb7114b843a04ddc38ee2bf9f1e40244570a`) from 1.6.0 (#736) |

- **OSS-1.1** The model is read normatively at 0.1.1. The query interfaces are normative at the tracked commit, because no official release contains them yet. When an official release does, it replaces the tracked commit for those parts.
- **OSS-1.2** A model document in the development-line format is accepted only with the explicit load option `ossie_format: development` (section 4.5). It is never accepted by default.

## 4.2 Conformance

- **OSS-2.1** Loading never rejects a document that the official 0.1.1 schema and reference validator both accept, except for the deviations of section 4.6.
- **OSS-2.2** An element the compiler cannot compile (an expression outside the accepted subset, an expression without an `ANSI_SQL` variant, an invalid metric) does not reject the model. It is marked **unusable** with a warning at load time, and a query that names it fails with the error Apache Ossie specifies, or the compiler's own code where Apache Ossie specifies none.
- **OSS-2.3** Where an official release ships conformance suites, passing all of them is required. Suites at the tracked commit run in CI; Layer 3 suites block the build from 0.7.0 on; Layer 2 suites block the build from the 1.6.0 gate on (7.1a), when the joins of the SQL form are implemented (SQJ); until then they run in study mode and do not block (QRY-5).
- **OSS-2.4** For the suites that block (OSS-2.3), an expected-failure list (`conformance/ossie/expected-failures.yaml`) names every suite case not yet passing. Each entry is keyed by the identity of its case (CS-4.4): `<suite>/<script>` for a script with one case, and `<suite>/<script>#<case id>` for each case of a script with several, such as `query/b08_many_to_many_chasm_trap#B8a`. Each entry has `reason`, `fixed_in` (the roadmap version expected to fix it: a version with its own row in a version table of roadmap sections 7.1 and 7.2, such as `1.8.0`, never a range such as `1.x`) and, once one exists, `issue` (the issue that will fix it). A stale list always fails the build, whether the suite blocks or not: an entry that names no vendored case, or a vendored case that does not pass and is not listed. For a suite that blocks, a case that passes while listed also fails the build. Layer 2 suites are reported against the same list but never fail the build until they block.
- **OSS-2.4a** The issue that makes a suite block removes, in the same pull request, the expected-failure entries of every case it makes pass; so does any issue that makes a listed case pass. An entry whose case still fails stays listed, with its `fixed_in` set to a later roadmap version.
- **OSS-2.4b** From 0.7.0, Layer 3 suites block (OSS-2.3). `just conformance ossie` then runs every Layer 3 case through the compiler and compares its result (CS-4.4); no Layer 3 case is only prepared or reported as not run. A listed case that does not pass is reported as an expected failure, and a listed case that passes fails the build (OSS-2.4). From the 1.6.0 gate, the same holds for Layer 2 suites: `just conformance ossie` runs every Layer 2 case through the compiler as CS-4.6 states.
- **OSS-2.5** The compiler never claims full conformance to an interface while any of its suite cases is in the expected-failure list.
- **OSS-2.6** Behavior that depends on an extension is non-portable and is never presented as Apache Ossie behavior, in documentation, explanations or diagnostics. Apache Ossie Layer 3 section 9 allows answering a query the specification rejects only when the query or model requests it explicitly; every extension of this compiler is such an explicit request.

## 4.3 Extensions are temporary

Every capability outside Apache Ossie is an extension under the `menura` namespace.

| Step | Trigger | Action |
|---|---|---|
| Active | No equivalent in the normative release | Supported |
| Deprecated | A new official release covers the capability | The native form is adopted; the extension emits a warning with a removal date |
| Migrated | Same release | `menura migrate` rewrites models to the native form |
| Removed | Next major version of the model contract | The extension is rejected with an error pointing to the native form |

- **OSS-3.1** Extensions SHOULD use the form Apache Ossie is most likely to adopt, so that migration is mechanical.

## 4.4 Release tracking

| ID | Requirement |
|---|---|
| OSS-4.1 | A scheduled CI job checks Apache Ossie releases and specification changes daily and opens an `ossie-watch` issue for each. A release is any tag `osi-X.Y.Z` or `osi-X.Y.Z-rcN`; a final tag ranks above its release candidates. A release issue is labeled `ossie-watch` and `spec` (OSS-4.5 updates the mapping first); a development-change issue is labeled `ossie-watch` and `impl` (OSS-4.4). |
| OSS-4.2 | A new official release opens a top-priority issue with the specification diff and the new suites already run against the compiler. |
| OSS-4.3 | Every new official release MUST be supported within **14 days**. |
| OSS-4.4 | A development-line change updates the tracked commit in its own pull request, with the suite results and the updated expected-failure list. |
| OSS-4.5 | `spec/ossie-mapping.md` lists each Apache Ossie rule with the specification rule and conformance cases that implement it, and is updated first on every change. |
| OSS-4.6 | The procedure is the `ossie-update` skill (`.claude/skills/ossie-update`). |
| OSS-4.7 | **Always the latest Apache Ossie.** Every decision about Apache Ossie, in a specification session, an `ossie-watch` issue or an Ossie update, reads `apache/ossie` at the head of its default branch, fetched at that moment, and its latest release tag; never a copy from memory or an older checkout. The issue or pull request names the commit and its date. |
| OSS-4.8 | **Whole-repository inventory.** Every Ossie update (OSS-4.2, OSS-4.4) reviews every top-level directory of `apache/ossie`, not only the conformance suites, and records each specification document, schema, suite, registry, API and example in the inventory of `spec/ossie-mapping.md` as implemented (with its rule), not applicable (with the reason and, when another project owns it, that project), or planned (with its roadmap version and issue). |

Watching is a project duty, not a runtime behavior: compilation stays a pure function (P2).

## 4.5 Development-line model reader

With `ossie_format: development`, E0.a and E0.b read the development-line format and map it to
the same internal model:

| Development line | Internal model |
|---|---|
| Flat root: `version`, `name`, `datasets`, `relationships`, `metrics` | One semantic model |
| `expression: {sql: …}` | The expression, interpreted as `OSSIE_SQL_2026` |
| `expression: {nonportable_dialects: […]}` | As `dialects` in 0.1.1. The key `dialects` is not part of this format: the schema rejects it (OSS-5.1) |
| `expression` with both `sql` and `nonportable_dialects` | `sql` is compiled, as `OSSIE_SQL_2026`; the `nonportable_dialects` entries are kept and not compiled, with `W0B-01` for each entry in a dialect other than `ANSI_SQL`, and no `W0B-02` |
| `datatype` on fields and metrics | Checked against the catalog type; a mismatch is `E0F-03` |
| Dataset-scoped `metrics` | Dataset metrics: one component each, referenced as `dataset.metric`. In their expressions a bare name is a field of that dataset, `source.column` is a source column, and `COUNT(*)` counts the dataset's rows. `AGG(reference)`, whatever the reference names, is outside the accepted subset (`E0F-02`, E0F-2.2): the catalog schema declares no measure columns, so a dataset's `source` is never a measure relation, and Apache Ossie Metric Scoping rule 9 requires rejecting the call |
| `version: 0.3.0.dev0` (or the tracked commit's version) | Accepted instead of E0B-3.1 |
| `datatype` values | Mapped to logical kinds by the table of OSS-5.2 |
| `nonportable_extensions` with object `data` | Extensions; ours use the same keys as in MDL-2 |
| Relationship `cardinality` | The direction of its steps (OSS-5.3) |
| `display_name` and `extended_metadata` on fields and metrics | Kept, never compiled (OSS-5.4) |

- **OSS-5.1** The development-line JSON Schema at the tracked commit is the structure of reference for this format. Its `uniqueItems` on `primary_key` and on each `unique_keys` entry is a name-uniqueness rule, so E0.d checks it with the comparison of E0D-1 and reports `E0D-01` (E0D-3.1), never an E0B code.
- **OSS-5.2** `datatype` mapping: `String` → `text`; `Integer` → `integer` (any width); `Decimal` → `decimal` (any precision and scale); `Float` → `float`; `Boolean` → `boolean`; `Date` → `date`; `DateTime` → `timestamp` without time zone; `DateTimeTz` → `timestamp` with time zone; `Time` → `time`. The schema decides first (OSS-5.1): a value outside its `datatype` enumeration is `E0B-05` and rejects the model. A value the schema accepts but this table does not map (today `Opaque`) makes the element unusable (`W0B-03`).
- **OSS-5.3** A relationship's `cardinality` sets the direction of its steps, as Apache Ossie Layer 3 section 4 states. `ManyToOne`, or no `cardinality`, is the relationship as in 0.1.1: one edge (E0E-2.2) from `from` to `to`. `OneToMany` is one edge from `to` to `from`: every rule of E0E, E3 and E4 reads the relationship with `from` and `to`, and `from_columns` and `to_columns`, exchanged, so `W0E-02` (E0E-3.2) tests the columns of the `from` dataset and a step crosses from `to` to `from` (E3-3.1). `OneToOne` is two edges with the relationship's name, one in each direction, and E0E-3.2 tests each, so `W0E-02` is reported once for each side whose columns are not a key of its dataset. The two edges of one `OneToOne` relationship never make two paths between a pair of datasets, because a path never repeats a dataset (E0E-2.4); a `paths` entry that names the relationship (QRY-4.3) takes the edge in the direction its path travels. A temporal relationship (VAL-2.1) whose `cardinality` is `OneToMany` or `OneToOne` is `E0C-73`, because its matching reads time on the `from` side only (VAL-2.8). The 0.1.1 format has no `cardinality`, so every relationship there is `ManyToOne`.
- **OSS-5.4** `display_name` and `extended_metadata` on fields and metrics are kept and never affect compilation or any contract, as E0B-3.5 states for `ai_context`. The schema checks their form (OSS-5.1), so a property on the wrong kind of object or an unknown enumeration value rejects the model with its E0B code. The `business` extension translates `display_name` and `description` and never replaces them (BIZ-1.2).

## 4.6 Declared deviations

Each deviation is deliberate, justified, and reported with its own code.

| ID | Apache Ossie behavior | Compiler behavior | Reason |
|---|---|---|---|
| DEV-1 | The 0.1.1 reference validator accepts duplicate YAML keys (the last value wins) | Duplicate keys are an error (`E0A-04`) | A document with two readings violates P1 |
| DEV-2 | 0.1.1 compares names exactly, and lets a key name a field twice | Names that differ only in case collide (`E0D-01`), and a `primary_key` or `unique_keys` entry that names one field twice, compared that way, is an error (`E0D-01`, E0D-3.1), as in the development line | Avoids models that break when the development rule becomes normative |
| DEV-3 | 0.1.1 needs no catalog | Every dataset `source` MUST be described by the catalog schema (`E0D-02`) | Types and nullability must be known to guarantee results (P1) |
| DEV-4 | 0.1.1 has no security | Datasets without `access` are inaccessible (P9), unless the load option `grant_authenticated_to_all: true` is set; that option is recorded in the explanation and the audit record of every plan | Deny by default |
| DEV-5 | The development line allows `AGG()` only of a dataset-scoped metric, in a model-scoped metric, and of a source measure, in a dataset-scoped metric over a measure relation | Derived, context and window metrics may use `AGG(metric)` of a model metric | 0.1.1 has only model metrics; the form migrates mechanically |
| DEV-6 | Layer 2 applies the engine's division semantics | Division by zero yields NULL (E0F-6) | The same result on every engine (P3) |
| DEV-7 | A model may contain several semantic models, or none (`semantic_model: []`) | `load` compiles exactly one: a document without any is rejected, and with more than one the load option `model_name` is required (`E0B-07`) | One handle, one model |
| DEV-8 | Layer 2 exposes only dataset-scoped metrics as measures | A 0.1.1 model metric whose every component has home dataset `D` is exposed as a measure of relation `D` in the SQL form (QRY-5.2) | 0.1.1 has no dataset-scoped metrics |
| DEV-9 | 0.1.1 sets no identifier length | Identifiers longer than 128 characters are rejected (`E0D-01`), as in the development line | Portability across engines |
| DEV-10 | `REGEXP_LIKE` and the `MILLISECOND` part of `EXTRACT` and `DATE_PART` are REQUIRED in `OSSIE_SQL_2026` | Outside the accepted subset (`E0F-02`, E0F-2.6) | Apache Ossie fixes neither the regular expression syntax nor whether milliseconds include the seconds, so engines return different results (P1) |
| DEV-11 | At the tracked commit `c964cb7`, a dataset `source` may be an object `{kind: "table", identifier: [...]}` and the development-line schema uses `if`/`then`/`else` and type lists | The development-line model is validated against the schema of `d4a0393`; a `source` that is not a string is `E0B-03` (wrong type) | The object form and the codes of those schema keywords are not specified yet (#884); planned for 1.7.0 |
