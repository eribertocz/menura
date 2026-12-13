# Extension: stable element identifiers

**Key:** `id` · **Attached to:** Dataset, Field, Relationship, Metric; member `id` of a `row_access` entry

## SID-1 Purpose

Give a model element an identifier that survives renames, so that `menura diff` reports a
renamed element as a rename instead of an unrelated removal and addition, and so that a host can
keep a reference to an element (a saved question, a glossary link) across renames. Apache Ossie
identifies every element by its `name` and lists explicit stable identifiers as a future
capability (Apache Ossie roadmap, "Stable identifiers across environments"); this extension is
deprecated when Apache Ossie defines them natively (section 4.3).

| ID | Rule |
|---|---|
| SID-1.1 | **Metadata only.** An `id` never changes a compilation result: the compiled plan, its SQL, parameters, explanation, lineage, warnings, `plan_hash` and cache key, the compile error, authorization and row policies are the same with or without ids, byte for byte. The integrity checks are the same too, except the document's `model_hash` (SID-3.4); so are the audit record and the description, except their model hash (`inputs.model`, `model_hash`) and, in the description, the `id` members (SID-4.2). The compiler never resolves an `id` in a query, an extension or an expression: elements are always referenced by name. |
| SID-1.2 | **Optional, element by element.** A model may declare ids on all of its elements, on some, or on none. A model without ids behaves exactly as before this extension, and so does `diff` between two such models (SID-5.6). |

## SID-2 Schema

On a dataset, field, relationship or metric, `id` is a key of the element's compiler extension
(MDL-2):

```json
{"namespace": "menura", "version": 1, "id": "metric-7f3c2a"}
```

It shares the entry with the element's other keys (E0C-2.2):

```json
{"namespace": "menura", "version": 1, "id": "met-rolling-3m",
 "window": {"base": "revenue", "time_dimension": "orders.order_date", "type": "trailing", "periods": 3, "grain": "month"}}
```

A row policy is not an Apache Ossie object, so its id is the optional member `id` of its
`row_access` entry (SCY-4):

```json
{"row_access": [{"name": "region_scope", "id": "pol-region", "condition": "region IN (USER_ATTRIBUTE('regions'))", "roles": ["analyst"]}]}
```

| ID | Rule |
|---|---|
| SID-2.1 | **Elements.** `id` is allowed on a dataset (summaries included), a field, a relationship, a model metric and, in the development format, a dataset metric; and as a member of a `row_access` entry. On the semantic model it is `E0C-05`. |
| SID-2.2 | **Syntax.** An id is a JSON string of 1 to 128 characters from the ASCII letters, digits, `.`, `_`, `:` and `-`, whose first character is a letter or a digit: `^[A-Za-z0-9][A-Za-z0-9._:-]{0,127}$`. UUIDs, ULIDs, slugs and URN-like forms (`urn:acme:metric:42`) fit. The compiler gives an id no meaning beyond its equality. |
| SID-2.3 | **Equality.** Two ids are equal when they are the same sequence of characters: comparison is exact and case-sensitive, in the model and in `diff` alike. An id is written everywhere exactly as declared. |
| SID-2.4 | **Uniqueness.** Ids are unique in the model, across every kind of element: no two elements, whatever their kinds, have ids that are equal after ASCII lower-case mapping (`E0C-80`). Ids that differ only in case are rejected so that a consumer that folds case never meets two elements with one id. |
| SID-2.5 | **Stability.** An id names one element for the life of the model: a modeler never changes an element's id and never gives a removed element's id to another element. The compiler cannot check this, because it reads one model at a time (P2); `diff` reports what the two documents declare (SID-5). |

## SID-3 Meaning

| ID | Rule |
|---|---|
| SID-3.1 | **Identity across versions.** Two elements of two versions of a model, of the same kind, that declare equal ids are the same element, whatever their names. Kinds are those of DEP-2 (`dataset`, `relationship`, `field`, `metric`, `policy`): a field may move to another dataset and a dataset metric may become a model metric under the same id, but a dataset and a metric never match. |
| SID-3.2 | **No identity from names alone when ids differ.** Two elements of the same kind and the same `object` (DEP-2) that both declare ids, and whose ids differ, are different elements: the old one was removed and a new one added under its name. |
| SID-3.3 | **Adoption and removal.** When only one of two elements with the same `object` declares an id, and neither is the same element as another by SID-3.1, they are the same element: adding ids to an existing model, or removing them, reports no change. |
| SID-3.4 | **Not a definition.** An id is not part of an element's definition: it is outside its definition hash (DEP-3.10), so adding, changing or removing an id never reports the element as `changed`. It is inside the model hash (E0H-3.2), as every element of the internal model is (E0H-2.1). It is outside the summary definition hash (E0H-3.3), every check `definition_hash` (CHK-3) and the security fingerprint (SEC-3.6), so it never invalidates summaries, evidence or caches. |

## SID-4 Outputs

| ID | Rule |
|---|---|
| SID-4.1 | **Model dependencies.** From contract version 1.2.0, each entry of the model-dependency document whose element declares an id has the member `id`, written as declared (DEP-2). Unusable elements keep theirs (DEP-3.3). Entries are still identified and ordered by `object` (DEP-3.2). |
| SID-4.2 | **Model description.** From contract version 1.4.0, each listed dataset, field and metric whose element declares an id has the member `id`, written as declared (DSC-3.11). An element that `describe` omits (DSC-3.1, DSC-3.2, DSC-3.7) shows no id, so an id reveals nothing about unauthorized or unusable elements. Relationships and policies are not in the description, so their ids are not either. |
| SID-4.3 | **Nowhere else.** No id appears in the compiled plan (its `result_schema`, lineage, explanation or warnings), the audit record, a compile error, the integrity-check document or the migration report. Lineage, `check_id` and every `target` keep naming elements by normalized name (PLN-4.4, CHK-2). |

## SID-5 Diff

`diff(old, new)` pairs the entries of the two model-dependency documents, kind by kind, and
classifies each pair and each entry left unpaired.

| ID | Rule |
|---|---|
| SID-5.1 | **Pairing by id.** Within one kind, an id carried by exactly one entry of `old` and by exactly one entry of `new` pairs those two entries. An id carried by more than one entry of a kind in either document pairs nothing (a document that `dependencies` produces never has such an id, SID-2.4; the rule keeps `diff` total and deterministic on any valid document). |
| SID-5.2 | **Pairing by name.** Each entry of `old` left unpaired by SID-5.1 is then paired with the entry of `new` left unpaired that has the same `object`, unless both entries carry an id (SID-3.2). |
| SID-5.3 | **Classification.** A pair with the same `object` is `changed` when the definition hashes differ and is not listed otherwise, as in DEP-4.2. A pair with different objects is a **rename**: it is listed as two entries, `{object: <old object>, change: "removed", renamed_to: <new object>, definition_changed}` and `{object: <new object>, change: "added", renamed_from: <old object>, definition_changed}`, where `definition_changed` is `true` exactly when the definition hashes differ. An entry of `old` left unpaired is `removed`, and an entry of `new` left unpaired is `added`, without those members. Because the element's own name is part of its definition hash (DEP-3.10), a pair whose own names differ always has `definition_changed: true`, and the rename itself is shown by `renamed_to` and `renamed_from`; `definition_changed` can be `false` only when the own name is kept, as for a field moved to another dataset under the same name. |
| SID-5.4 | **Compatible reading.** A rename keeps the meaning that a renamed element is removed and added (DEP-4.2): a consumer that ignores `renamed_to`, `renamed_from` and `definition_changed` reads a rename as under contract version 1.0.0. The one new reading is SID-3.2: one `object` can appear twice in `changes`, `removed` then `added` (SID-5.5), which contract version 1.0.0 never gives. A renamed element's dependents are reported only when their own definitions change, as DEP-4.2 states; a field renamed under the same id changes the expression tree of every metric that reads it (E0H-1.3), so those metrics are `changed`. |
| SID-5.5 | **Order.** `changes` keeps the order of DEP-4.3. When two entries have the same `object` (SID-3.2), the `removed` entry comes first. The two entries of a rename are each placed by their own `object`. |
| SID-5.6 | **Without ids.** When neither document carries an id, SID-5.1 pairs nothing and SID-5.2 pairs exactly the entries DEP-4.2 compares, so `changes` is the one contract version 1.0.0 gives. The same holds for a document of model-dependencies contract version 1.0.0 or 1.1.0, which has no `id` member. |
| SID-5.7 | **Determinism.** `diff` stays a pure function of the two documents (DEP-4.1); the pairing depends on no order other than the documents' own, and the same two documents give the same diff, byte for byte after canonical JSON (P3). The compiler never infers a rename from equal definition hashes or similar names (P1). |

## SID-6 Diagnostics

| Code | Stage | Condition |
|---|---|---|
| `E0C-79` | E0.c | An `id` is a string that does not match SID-2.2 |
| `E0C-80` | E0.c | Two elements declare ids that are equal after ASCII lower-case mapping (SID-2.4) |

### SID-6.1 Validation details

| ID | Rule |
|---|---|
| SID-6.1.1 | **Shape, in E0.c.** An `id` that is not a JSON string is `E0C-03`; a string that does not match SID-2.2, the empty string included, is `E0C-79`. `id` on the semantic model is `E0C-05` (SID-2.1). In a `row_access` entry, `id` is an optional member checked the same way (SCY-5.1.5). |
| SID-6.1.2 | **Duplicates.** Ids are taken in document order of the `data` members that declare them (E0-4.3); within one `data` member, the element's own `id` comes first, then the `id` of each `row_access` entry in list order. `E0C-80` is reported once for each id equal, after ASCII lower-case mapping, to an id taken before it, located at the `data` member that declares the later id (E0C-2.6), as `E0C-04` is located at the later entry. Its message names the id and the `object` (DEP-2) of the first element that declares it. Only ids that E0.c reads take part: the `id` of an entry of ours that passes the common rules (E0C-2: no `E0C-01`, `E0C-02`, `E0C-05` or `E0C-06` on the entry, and no `E0C-03` for a `data` without a JSON form, E0C-2.8), an entry that follows another on the same object (`E0C-04`) included; and, in the `row_access` list of such an entry, the `id` of each item that reports none of the codes of SCY-5.1.5 and SID-6.1.1 (`E0C-02`, `E0C-03`, `E0C-45`, `E0C-47`, `E0C-79`). An `id` that is `E0C-03` or `E0C-79` takes part in no `E0C-80` check, and neither does an `id` on the semantic model, whose entry is then `E0C-05`. |
| SID-6.1.3 | **Every element counts.** Ids of unusable elements, of summaries and of dataset metrics count for uniqueness, and stay in the model-dependency document (SID-4.1). |
| SID-6.1.4 | **No warning for partial ids.** A model with ids on some elements only reports nothing (SID-1.2). |
| SID-6.1.5 | **Disposition.** `E0C-79` and `E0C-80` reject the model, as every `E0C` code except `E0C-37` does (E0-4.2). |
