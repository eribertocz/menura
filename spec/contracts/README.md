# Contracts

Every document that crosses a module boundary. Each has a JSON Schema in `schemas/` and valid
examples in `examples/`, all checked in CI.

| Contract | `contract` value | Direction | Chapter |
|---|---|---|---|
| Semantic model | Apache Ossie document | In | [model.md](model.md) |
| Catalog schema | `menura.catalog_schema` | In | [catalog.md](catalog.md) |
| Catalog state | `menura.catalog_state` | In | [catalog.md](catalog.md) |
| Query | `menura.query` | In | [query.md](query.md) |
| Security context | `menura.security_context` | In | [security-context.md](security-context.md) |
| Permissions (from Menura 1.9.0) | `menura.permissions` | In | [permissions.md](permissions.md) |
| Compiled plan | `menura.compiled_plan` | Out | [compiled-plan.md](compiled-plan.md) |
| Compile error | `menura.compile_error` | Out | [compiled-plan.md](compiled-plan.md) |
| Audit record | `menura.audit_record` | Out | [compiled-plan.md](compiled-plan.md) |
| Model description | `menura.model_description` | Out | [model-description.md](model-description.md) |
| Integrity checks | `menura.integrity_checks` | Out | [integrity-checks.md](integrity-checks.md) |
| Model dependencies | `menura.model_dependencies` | Out | [model-dependencies.md](model-dependencies.md) |
| Model diff | `menura.model_diff` | Out | [model-dependencies.md](model-dependencies.md) |
| Migration report | `menura.migration_report` | Out | [migration-report.md](migration-report.md) |
| Split report (from Menura 1.9.0) | `menura.split_report` | Out | [permissions.md](permissions.md) |

The obligations of an executor that runs a compiled plan are rules, not a document: [executor.md](executor.md).

## Public contracts

- **CON-0.1** Every contract listed above is **public**: it is the only interface other modules may rely on. Anything not in a contract (internal types, plan nodes, crate APIs other than the public functions) is private and may change at any time.
- **CON-0.2** A contract is published as its chapter, its JSON Schema and its examples, in this repository, under the Apache 2.0 license. Any module, in any language, can implement a producer or consumer from them alone, without depending on the compiler's code.
- **CON-0.3** Each release attaches every JSON Schema as a release asset (the `release-assets` workflow, CI-2), and each schema keeps a stable `$id` per contract version. The `$id` base is `https://eribertocz.github.io/menura/`, fixed from 1.0.0. A `$id` is an identifier, never dereferenced: validation uses the schemas embedded in the release and works offline (P2).
- **CON-0.4** Changing a public contract follows the evolution rules of architecture section 3.3.
- **CON-0.5** Former name. The project is **Menura**; its former name was `semantic_compiler`. Through major version 1 of the contracts, an input document whose `contract` is `semantic_compiler.<name>` is read exactly as `menura.<name>`, with a deprecation warning: `WCAT-05` for catalog documents, `WQRY-01` for a query and for a security context. The extension namespace `semantic_compiler` is accepted beside the configured one, with `W0C-02` (E0C-1). The compiler always writes output documents with `menura.<name>`. Through major version 1 every schema also accepts the former name, so documents written before the rename (an audit record, for example) still validate. The command-line binary `semantic-compiler` remains an alias of `menura`, with the same arguments and results. Removing an alias narrows the schemas, so every alias is removed together at the next major version (2.0.0), whose release notes announce the removal (architecture section 3.3, item 6); until then the warnings above are the deprecation notice.
  - `WCAT-05` is located at `/contract` of its document. It is reported only for a document that is otherwise admitted (a rejected schema or an ignored state already has its own code). A schema's `WCAT-05` comes before the E0 warnings (E0-3.2), and a state's comes after them (ARC-5.2).
  - `W0C-02` is located like every E0.c diagnostic, at the entry's `data` member (E0C-2.6). It is reported for every entry read through the former namespace, whatever else that entry reports. When the `namespace` load option is set to `semantic_compiler`, that namespace is the configured one, and no `W0C-02` is reported.
  - Queries and security contexts already accept both names through their schemas. `WQRY-01` arrives with E1 (0.3.0).

## Shared rules

- **CON-1** JSON Schema 2020-12. All objects closed (`additionalProperties: false`), except Apache Ossie objects, which follow the Apache Ossie schema. A JSON document that holds the same member name twice in one object, names compared code point by code point after unescaping, is not valid JSON (RFC 7493 section 2.3), at any depth and for every input document of a contract: each reader reports it with its code for a document that is not valid JSON (E1-2.2, SEC-3.8, CAT-9.1), so no reader ever chooses one of the two values. The `data` text of a model extension entry is not such a document: E0C-1.3 and E0C-2.7 govern its repeated members.
- **CON-2** Hashes are SHA-256 over RFC 8785 canonical JSON, written as 64 lowercase hex digits, with no prefix, in every contract.
- **CON-3** Versions evolve as in architecture section 3.3.
- **CON-4** Value encoding. Because RFC 8785 serializes numbers as IEEE-754 doubles, every value whose exact value matters is a JSON **string** in canonical form: integers outside ±(2^53 − 1), every decimal (`"-12.50"`: optional minus, digits, `.` and exactly `scale` digits; with scale 0 there is no `.`; the integer part has no leading zeros except a single `0`; zero is never negative, so it is written `0`, `0.00`, …), dates (`YYYY-MM-DD`), times (`HH:MM:SS` plus `.` and 1–9 fraction digits only when non-zero, trailing zeros removed), timestamps (`YYYY-MM-DDTHH:MM:SS` with the same fraction rule; with `with_time_zone`, converted to UTC and suffixed `Z`; without, no suffix), and UUIDs (lowercase, hyphenated). Integers within ±(2^53 − 1), booleans and NULL use JSON numbers, booleans and `null`. Floats use JSON numbers. This applies to parameters, security attributes and every hashed document.
- **CON-5** Ordering. "Ordered by name" means ordered by the normalized identifier compared as a sequence of Unicode code points. Identifier normalization (E0D-1) uses Unicode simple upper-case mapping, so the length of an identifier never changes.

## Evolution

Architecture section 3.3 states the principles; these rules make them testable. A contract's
direction (In or Out) is the one of the table above.

- **CON-6.1** **Transition window.** A deprecated form stays accepted, with its deprecation warning (CON-6.2), by every Menura release from the one that deprecates it up to the next Menura major version, which removes it. Every form deprecated in Menura 1.x is removed in 2.0.0, together with the aliases of CON-0.5. A new major version of an input contract arrives only with a Menura major version, and every release of that Menura major version also accepts the previous major version of the contract, as a deprecated form.
- **CON-6.2** **Deprecation warning.** Reading a deprecated form reports a warning with a code of its own, stable across releases, located at the deprecated member. Its diagnostic carries `removal`: the Menura version that removes the form, `MAJOR.0.0` (`"2.0.0"` for every deprecation of Menura 1.x). Only deprecation warnings carry `removal`. They are `WCAT-05`, `W0C-02` and `WQRY-01` (CON-0.5), `WQRY-02` (QRY-3.5), `W0B-04` (DEV-12), `W0C-03` and `WQRY-03` (MDL-2.6), and the warning of every extension that an Apache Ossie release replaces (section 4.3).
- **CON-6.3** **Input contracts.** A minor version of an input contract only adds optional members or new values. A document valid under an earlier minor version of the same major version stays valid and keeps its meaning.
- **CON-6.4** **Output contracts.** A minor version of an output contract may add optional members, and nothing else. Removing a member, making one required, changing a member's type or meaning, and adding a value to an existing enumeration are major changes. Consumers MUST ignore members they do not know. Each release attaches beside every output contract's schema (CON-0.3) its **consumer schema**, `<name>.consumer.schema.json`: the schema with every `"additionalProperties": false` removed, and `/consumer` appended to its `$id`. It is generated from the schema by the release tooling, never written by hand.
- **CON-6.5** **Compatibility suite.** On every pull request, the inputs and outputs captured at each release tag are replayed against the current compiler, as CS-6 states.
- **CON-6.6** **Rust surface.** The supported Rust surface is the set of items that the crate `core` exports at its root, which declares that set in its documentation. No item of it exposes the internal model: `core` does not re-export `InternalModel`. Every other public item of any crate is internal (CON-0.1) and may change in any release. A change that breaks an item of the supported surface, as it was at the latest release tag, is made only in a Menura major version; the `contracts` check compares the surface with that tag (CI-1).
- **CON-6.6a** **An extensible surface.** From Menura 1.8.0, every struct and enum of the supported Rust surface (CON-6.6), and every struct and enum that one of its fields, variants or signatures names, is `#[non_exhaustive]`, so that a minor version can add a member of a contract (CON-3) without breaking the surface. The `contracts` check fails on a struct or enum of that set that is not. A type that was exhaustive at the latest release tag gains a member only in the release after it became `#[non_exhaustive]`, as CON-6.6 requires; so the members of `menura.model_description` 1.6.0 (DSC-3.13, DSC-3.14) come in Menura 1.9.0, `DescribedMetric` being exhaustive at `v1.7.0`.
