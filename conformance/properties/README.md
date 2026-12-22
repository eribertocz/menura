# Failure corpus of the property tests (T10)

Every input set that once failed a property is kept here, reduced to the smallest form that still
fails, and every run replays the whole corpus before it generates inputs (CS-1, T10):

- `security/<entry>/input.json`: T6, the security property;
- `policy-nodes/<entry>/input.json`: T7, policy nodes survive E5;
- `determinism/<entry>/input.json`: T8, determinism on generated inputs.

`input.json` is the generated input set as the property tests read it: the datasets with their
fields, rows and row policies, the relationships, the metrics, the roles, the attributes, the
security context and the query. `just property-input <seed> <index> <directory>` writes it, with
the documents rendered from it, for the input set `index` of `seed` that a failure reports.

The pull request that fixes the failure adds the entry, with a conformance case for the rule the
fix concerns (T5). An entry is never removed.
