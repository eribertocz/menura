# Contract: semantic model

**Owner:** Apache Ossie (core) and `menura` (extensions) · **Producer:** modeling · **Consumer:** compiler

## MDL-1 Format

- **MDL-1.1** A model is one Apache Ossie document, in YAML or JSON, valid against the official Apache Ossie 0.1.1 schema, or against the development-line schema with the load option `ossie_format: development` (section 4.5).
- **MDL-1.2** A document is read the way the official Apache Ossie loader reads it. The exact reading rules (duplicate keys, merges, encodings) are specified in stage E0.

## MDL-2 Extensions

Every capability outside Apache Ossie is carried in the object's `custom_extensions` entry
(Apache Ossie 0.1.1), in this exact shape:

```yaml
custom_extensions:
  - vendor_name: COMMON
    data: >-
      {"namespace": "menura", "version": 1, "<extension key>": { ... }}
```

- **MDL-2.1** At most one `menura` entry per object; through major version 1 of the contracts an entry under the former namespace `semantic_compiler` counts as a `menura` entry (CON-0.5). Other vendors' entries are preserved and ignored.
- **MDL-2.2** `data` MUST be a JSON object with `namespace` and `version`. An unknown `version` is an error.
- **MDL-2.3** The namespace value is set by the `namespace` load option (architecture section 3.5) and defaults to `menura`; it is not a build setting; all rules refer to it by that default. Through major version 1, `semantic_compiler` is also accepted (CON-0.5).
- **MDL-2.4** In the Apache Ossie development line the same entry is called `nonportable_extensions` and `data` is an object. The reader accepts that form only with `ossie_format: development` (section 4.5). `menura migrate` does not convert between the two forms (MIG-3.3).
- **MDL-2.5** A `COMMON` entry whose `namespace` differs from the configured one is someone else's and is kept uninterpreted (E0C-1.1), in models and in queries alike.
- **MDL-2.6** **Vendor token.** Apache Ossie's vendor registry gives each vendor or tool its own token and has no shared, cross-vendor token (`extensions/vendors.md`); the development-line schema accepts any non-empty `vendor_name`, while the 0.1.1 schema allows only a closed list that contains `COMMON` and no token of this compiler. So: (1) in a 0.1.1 model, our entry uses `vendor_name: COMMON`, as above; (2) in a development-line model (`nonportable_extensions`, MDL-2.4) and in a query (QRY-4), our entry uses `vendor_name: MENURA`, with `data` of the same shape; (3) there, a `COMMON` entry whose `namespace` is the configured one is still read as ours, and reports `W0C-03` (models) or `WQRY-03` (queries) with `removal` `"2.0.0"` (CON-6.2), located at its `vendor_name`; (4) a `MENURA` entry whose `namespace` differs from the configured one is kept uninterpreted, like MDL-2.5; (5) the at-most-one rule of MDL-2.1 counts `MENURA` and `COMMON` entries of ours together (`E0C-04`).

| Extension key | Object | Specified in |
|---|---|---|
| `additivity` | Metric | [additivity](../extensions/additivity.md) |
| `populations` | Dataset | [population](../extensions/population.md) |
| `derived` | Metric | [derived](../extensions/derived.md) |
| `context` | Metric | [context](../extensions/context.md) |
| `window` | Metric | [window](../extensions/window.md) |
| `security_context` | Model | [security](../extensions/security.md) |
| `access` (with optional `fields`), `row_access` | Dataset | [security](../extensions/security.md) |
| `aggregate` | Dataset | [summaries](../extensions/summaries.md) |
| `temporal` | Relationship | [validity](../extensions/validity.md) |
| `id` | Dataset, Field, Relationship, Metric (model and dataset metrics); member of a `row_access` entry | [id](../extensions/id.md) |
| `business` | Dataset, Field, Metric (model and dataset metrics) | [business](../extensions/business.md) |

## MDL-3 Hash

- **MDL-3.1** The model hash is defined in E0H-3.2.
