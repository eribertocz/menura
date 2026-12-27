# 0008 Ontology direction (F23)

Item 9 is superseded in part by [0010](0010-backward-compatibility.md), item 5.

## Context

The maintainer set the direction for the ontology of the platform on 2026-12-17. The ontology is thin, virtual, deterministic and read-only. It is the business map of concepts, relationships, identity, constraints and mappings to tables, defined over the existing tables. It copies no data and uses no graph database and no AI.

Its standard is Apache Ossie Layer 4, today an unreleased draft (`0.3.0.dev0`). The platform architecture (version 4, section 10.1) proposes this split:
- Menura loads, validates, binds, resolves paths, applies policies and compiles ontology requests.
- The executing service (Accipiter) runs them.
- The ontology of each company is content, kept with its semantic model.

A fit analysis by the specification session answered ten questions and proposed decisions D1–D11. The maintainer accepted all of them.

States, events, actions and write-back are out of scope. So are reasoning over the map, RDF, OWL or SHACL as an engine (export only, later), and graph query languages other than as a surface compiled to SQL.

## Decision

1. **Ownership (D1).** Menura compiles; the executing service executes, and adds identity, cache, audit, receipts and the doors to discover and query concepts. The ontology is content. There is no new repository: a separate engine would need Menura's private representations, or would duplicate the loader, the binding and the authorization.
2. **Shape (D2).** An `ontology` crate in this repository, behind a Cargo feature that is off by default. Its contracts are experimental, at versions `0.x`. A build or call that does not use it produces byte-identical output. The crate depends on `contracts`, `model`, `expressions` and the output of E0. `core` depends on it only with the feature on.
3. **Lowering (D3).** An ontology query has the meaning of an equivalent `menura.query` over the semantic model. The crate produces that query, and the existing stages compile it. The crate never emits SQL and never builds plan nodes.
4. **Security (D4).** The ontology declares no access rules of its own. Policies are enforced only by the existing security stage.
   - A concept is visible exactly when every field its object mappings read is visible.
   - A relationship is visible exactly when every concept playing one of its roles is visible, and every field its link mappings read is visible.
   - A hidden concept or relationship is indistinguishable from a nonexistent one in lists, errors, suggestions and counts.
5. **Frozen contracts (D5).** No contract frozen at 1.0.0 changes while the ontology is experimental, not even by a minor version. New shapes are new experimental contracts:
   - `menura.ontology_query`
   - `menura.ontology_compilation`
   - `menura.ontology_description`
   - `menura.ontology_dependencies`
   - `menura.ontology_checks`

   The compiled plan of the lowered query is returned unchanged.
6. **Prerequisites (D6).** F4 (row listings), F9 (one-to-many paths) and F10 (one-to-one both ways) are released first, as ordinary features of the 1.x line, before the ontology.
7. **Roadmap (D7).** F23 leaves P3 "investigated only". It is planned after 1.10.0, in the 1.x line, experimental. Its start conditions are:
   1. The maintainer declares the minimum work of the BI application and of the AI layer done. The specification-only phase 0 may start then.
   2. Implementation also needs an official Apache Ossie release, or release candidate, that contains the ontology structure and mapping documents.
   3. Implementation also needs F4, F9 and F10 released.
8. **Leaving draft (D8).** For the structure and mapping phases, "the standard leaves draft" means such a release. Derivations wait until their expressions are defined.
9. **Query (D9).** Menura defines a minimal experimental ontology query until Apache Ossie defines one. Menura then adopts Ossie's and deprecates its own through the extension lifecycle (section 4.3).
10. **Refusal (D10).** Recursive derivations are refused in the first version. So is every part the draft leaves open: the expression form of `derived_by` and `requires`, and several object mappings of one concept. Each is marked unusable with a typed warning and refused with a typed error (P1, OSS-2.2).
11. **Upstream (D11).** The open points are raised with Apache Ossie as issues in its repository, under item J of decision 0004. The open points are the expression form, recursion, several mappings and the query interface. The maintainer opens the issues, or approves them.

Planned phases:

| Phase | Content |
|---|---|
| 0 | Specification: the ontology chapter, the experimental contracts and the visibility rule |
| 1 | Load, validate and describe an ontology; its dependencies and diff |
| 2 | Compile and explain ontology queries for populations and links |
| 3 | Check queries for `requires` and multiplicities; non-recursive derivations once defined |
| 4 | Normative switch to the official release, its conformance suites, and the end of the experimental mark |

## Consequences

- Nothing changes in the current roadmap rows. F4, F9 and F10 still need their version slots, which the maintainer sets.
- One compiler and one security stage serve both the semantic model and the ontology.
- The executing service plans against the functions of phases 1–3, through the experimental contracts.

## Rules changed

Roadmap backlog 7.4 entries F4, F9, F10 and F23. Decision 0004: the P3 line and its amendment. The ontology chapter and its rules are written in phase 0.
