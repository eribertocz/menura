# Extension: business metadata

**Key:** `business` · **Attached to:** Dataset, Field, Metric

## BIZ-1 Purpose

Declare once in the model the business facts that consumers show beside an element: the unit of
its values, who owns it, whether it is certified, and its name, description and synonyms in other
languages. Apache Ossie defines `description`, `display_name`, `ai_context` (with its recommended
`synonyms`) and `extended_metadata`, but no unit, owner, certification or localization yet (Apache
Ossie roadmap; extended metadata, part 2). This extension adds only those; each key is deprecated
when Apache Ossie defines it natively (section 4.3).

| ID | Rule |
|---|---|
| BIZ-1.1 | **Metadata only.** `business` never changes a compilation result: the compiled plan, its SQL, parameters, result schema, explanation, lineage, warnings, `plan_hash` and cache key, the compile error, authorization, row policies and every check of the integrity-check document (every member except the document's `model_hash`, which BIZ-5.1 changes) are the same with or without it, byte for byte. A unit is never converted or checked against a query, a certification never permits or refuses a query, and a synonym or translated name is never resolved as a reference: elements are referenced by name only (P1). |
| BIZ-1.2 | **No duplication of Apache Ossie.** Base-language text stays in the Apache Ossie members: the name, `label` or `display_name`, `description`, and synonyms in `ai_context.synonyms`. `business` has no key for any of them; it holds their translations only (BIZ-2.4). |
| BIZ-1.3 | **Non-portable.** Business metadata is compiler behavior, never Apache Ossie behavior (OSS-2.6). |

## BIZ-2 Schema

```json
{"namespace": "menura", "version": 1, "business": {
  "unit": {"currency": "EUR"},
  "owner": "Finance analytics",
  "certification": {"status": "certified", "date": "2026-11-02", "authority": "Data governance board"},
  "translations": {
    "de-DE": {"display_name": "Umsatz", "description": "Fakturierter Nettoumsatz", "synonyms": ["Erlös", "Erlöse"]},
    "fr": {"display_name": "Chiffre d'affaires"}
  }}}
```

`business` is a non-empty object. Each key is optional:

| ID | Key | Allowed on | Meaning |
|---|---|---|---|
| BIZ-2.1 | `unit` | Field, Metric | The unit of every value of the element: an object with exactly one member, `currency` (an ISO 4217 alphabetic code: three upper-case ASCII letters, such as `EUR`) or `ucum` (a case-sensitive code of the Unified Code for Units of Measure, such as `kg`, `h`, `%`, `kW.h` or `{orders}`). The element's result type is numeric (BIZ-3.3). |
| BIZ-2.2 | `owner` | Dataset, Field, Metric | The team, role or person accountable for the element's definition: a non-empty string. |
| BIZ-2.3 | `certification` | Dataset, Field, Metric | An object with `status` (required): `draft`, `certified` or `deprecated`; `date` (optional): the date of that status, `YYYY-MM-DD` as CON-4 writes dates; `authority` (optional): who decided it, a non-empty string. |
| BIZ-2.4 | `translations` | Dataset, Field, Metric | A non-empty object whose member names are language tags (BIZ-3.4) and whose values are non-empty objects with any of: `display_name` (a non-empty string: the name to show in that language), `description` (a non-empty string), `synonyms` (a non-empty list of non-empty strings without repeats: the element's synonyms in that language). |

## BIZ-3 Values

| ID | Rule |
|---|---|
| BIZ-3.1 | **Currency codes.** `currency` is checked by form only (`^[A-Z]{3}$`), never against the list of ISO 4217 codes: the list changes over time, and validity must not depend on a table outside the specification (P3). |
| BIZ-3.2 | **UCUM codes.** `ucum` is checked by form only: one or more printable ASCII characters other than space (U+0021 to U+007E), and every `{` closed by a `}` before the next `{`, with no `}` outside a pair. The compiler does not parse the UCUM grammar or check that a unit exists. A dimensionless count is written with a UCUM annotation, such as `{orders}`; a percentage is `%`; a ratio is `1`. |
| BIZ-3.3 | **Numeric elements only.** `unit` is allowed only on a field or metric whose logical type has kind `integer`, `decimal` or `float`. It is checked when E0.f gave the element a logical type, even if a later substage makes it unusable (E0.g, E0.h); an element E0.f could not type is not checked (as POP-4.5 states for populations). |
| BIZ-3.4 | **Language tags.** A member name of `translations` is a language tag of BCP 47 (RFC 5646) restricted to `language["-" script]["-" region]`, written in its canonical case: `language` is 2 or 3 lower-case ASCII letters, `script` 4 ASCII letters with only the first upper-case, `region` 2 upper-case ASCII letters or 3 digits: `^[a-z]{2,3}(-[A-Z][a-z]{3})?(-([A-Z]{2}|[0-9]{3}))?$` (`de`, `de-CH`, `zh-Hant-TW`, `es-419`). Tags are checked by form only, never against the IANA registry. Member names are compared as exact strings, so a repeated tag is `E0C-06` (E0C-2.7); tags that are aliases of each other (such as `deu` and `de`) are different members. |
| BIZ-3.5 | **Dates.** `date` is a date of the proleptic Gregorian calendar from `0001-01-01` to `9999-12-31` (`2026-02-30` is invalid). The compiler never compares it with the current date (P2). |
| BIZ-3.6 | **Strings.** Every string is kept exactly as declared, read into the JSON data model: no trimming, case change or Unicode normalization. Synonyms are repeats when they are the same sequence of code points. List order is kept. |
| BIZ-3.7 | **Translated synonyms are not base synonyms.** The base-language synonyms of an element are its `ai_context.synonyms` (BIZ-1.2). A translation's `synonyms` never repeat, replace or extend them. |

## BIZ-4 Description

| ID | Rule |
|---|---|
| BIZ-4.1 | **Exposure.** From contract version 1.4.0 of the model description, each listed dataset, field and metric whose element declares `business` has the member `business`: the declared object, with the same members and values (BIZ-3.6). An element `describe` omits (unauthorized, DSC-3.1; a summary, DSC-3.2; unusable or of an unsupported type, DSC-3.7) shows no business metadata. |
| BIZ-4.2 | **Security.** Business metadata is visible exactly when its element is: a field restricted to roles the context does not hold (SCY-3.1, SCY-3.1a) is absent with its `business`, and so is a metric restricted through its components (SCY-5.1.8). No `business` member of an authorized element is removed or changed for a user. Business metadata holds no data values or attribute values (DSC-3.3); like `description`, its text is written by the modeler, who must not put in it what the element's audience may not read. |
| BIZ-4.3 | **Trust.** `business` text is model content, as `label` and `description` are: a host presents it as data, never as instructions. It carries no trust label of its own (DSC-3.6 labels `ai_context` only). |
| BIZ-4.4 | **Not in other contracts.** `business` appears in no other output: not in the model-dependency document or the model diff, so a business change, an owner or certification change included, is never reported as a `changed` element (DEP-3.10), nor in the compiled plan, the audit record, a compile error or the integrity-check document. |

## BIZ-5 Hashes

| ID | Rule |
|---|---|
| BIZ-5.1 | **Model hash.** `business` is part of the internal model (E0H-2.1), because `describe` returns it, so it is covered by the model hash (E0H-3.2): the `model_hash` of a description identifies the business metadata it shows (DSC-2). |
| BIZ-5.2 | **No other hash.** `business` is outside every definition hash (DEP-3.10), the summary definition hash (E0H-3.3), every check `definition_hash` (CHK-3) and the security fingerprint (SEC-3.6). It is outside the `plan_hash` and the cache key because it changes no plan (BIZ-1.1): editing a synonym never invalidates a cached result, a summary or integrity evidence. |

## BIZ-6 Diagnostics

| Code | Stage | Condition |
|---|---|---|
| `E0C-81` | E0.c | A `unit` member value is not of the form of BIZ-3.1 (`currency`) or BIZ-3.2 (`ucum`) |
| `E0C-82` | E0.c | A certification `date` is a string that is not a valid date (BIZ-3.5) |
| `E0C-83` | E0.c | A member name of `translations` is not a language tag of BIZ-3.4 |
| `E0C-84` | E0.c | A `synonyms` list repeats a string (BIZ-3.6) |
| `E0C-85` | E0.f | `unit` on a field or metric whose logical type is not `integer`, `decimal` or `float` (BIZ-3.3) |

### BIZ-6.1 Validation details

| ID | Rule |
|---|---|
| BIZ-6.1.1 | **Shape, in E0.c.** `business`, `unit`, `certification`, `translations` and each translation are objects; `owner`, `status`, `date`, `authority`, `display_name`, `description` and each synonym are strings; `synonyms` is a list. A wrong type, a missing `status`, a `status` outside its set, an empty object, list or string, or a `unit` without exactly one member is `E0C-03`. An unknown key is `E0C-02`, `unit` on a dataset included. `business` on a relationship or the semantic model is `E0C-05`. `business` is allowed on model metrics and on dataset metrics of the development format. |
| BIZ-6.1.2 | **Value codes.** The value checks of `E0C-81`–`E0C-84` run only on values of the right JSON type: a `date` that is a number is `E0C-03`, never `E0C-82`. Each offending value is reported once; all are located at the entry's `data` member (E0C-2.6), so they are ordered as E0-4.3 states: by code, then, for one code, in their order within `data`. |
| BIZ-6.1.3 | **Type check, in E0.f.** `E0C-85` runs after E0.f has typed the element, only when E0.c did not fail (E0-3.3), and only when E0.f gave the element a logical type (BIZ-3.3). |
| BIZ-6.1.4 | **Disposition.** `E0C-81`–`E0C-85` reject the model, as every `E0C` code except `E0C-37` does (E0-4.2). No business value makes an element unusable, and a `deprecated` certification adds no warning (BIZ-1.1). |
