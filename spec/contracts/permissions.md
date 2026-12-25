# Contract: permissions

**Contract version:** 1.0.0 · **Owner:** `menura` · **Producer:** the host that governs permissions (Ceyx writes it, Accipiter stores and activates it) · **Consumer:** compiler · **From:** Menura 1.9.0

## PRM-1 Purpose

The permissions document holds who may see what, apart from the model: the roles and attributes
(`security_context`), and for each dataset its `access` and `row_access`. It is joined to the model
when the model is loaded. One document owns the permissions of a model, so a model and its
permissions can be published and changed separately, and nothing merges two sources.

With a permissions document, a user in several roles sees the union of what each role sees on its
own, across datasets too (PRM-5). Security written in the model keeps the table-by-table
combination of E4-6.2.

## PRM-2 Document

| Field | Required | Rule |
|---|---|---|
| `contract` | Yes | `menura.permissions` |
| `contract_version` | Yes | Semantic version, accepted as in CAT-3.2 |
| `semantic_model` | Yes | Name of the semantic model it applies to, compared under E0D-1.3 |
| `security_context` | Yes | As in SCY-2 and SCY-5.1.2 |
| `datasets` | Yes (may be empty) | One entry per dataset, ordered as the author wishes: `name` (required, a dataset of the model, compared under E0D-1.3), `access` (required, as in SCY-3) and `row_access` (optional, as in SCY-4) |

Schema and example: `schemas/permissions.schema.json` and `examples/permissions.example.json`, which land with the implementation (WF-6.3a), together with the rows of `menura.permissions` (In) and `menura.split_report` (Out) in the contract table of the contracts README, which CI reads. The schema is closed (CON-1); `access` and `row_access` entries have the shape SCY-5.1.3 and SCY-5.1.5 give them.

## PRM-3 Loading

- **PRM-3.1** **Inputs.** `validate`, `load` and every function or command that loads a model (architecture section 3.5) take an optional permissions document. Without one, loading is unchanged.
- **PRM-3.2** **Order of checks.** After the model loads through E0 without errors: the document is JSON (`EPRM-01`, at the empty pointer), then `contract` and `contract_version` (`EPRM-02`), then the JSON Schema (`EPRM-01`, at the first violation), then `semantic_model` names the loaded semantic model (`EPRM-03`), then each rule of PRM-4 in document order. The first failure stops the load, as an E0 error does.
- **PRM-3.3** **One owner.** When a permissions document is passed, the model contains no `security_context`, `access` or `row_access`: each one present is `EPRM-04`, located at that member of the model. Nothing is merged.
- **PRM-3.4** **Load options.** `grant_authenticated_to_all: true` together with a permissions document is `EPRM-05`, at the empty pointer of the permissions document.
- **PRM-3.5** **Joined model.** The document's members are validated as the security extension validates the same members in the model (SCY-5, SCY-5.1), against the loaded model, with the same codes; and every dataset the document does not name is a dataset without `access` (SCY-3.0, `W0C-41`, located at the dataset in the model). The joined internal model is the one E1 to E6 and `describe` read.
- **PRM-3.6** **Identity.** The model hash (E0H-3.2) covers the joined internal model, permissions included, so it changes when permissions change. The audit record also carries the hash of the permissions document as passed (PLN-6.3). The cache key needs no change: it is built from `plan_hash`, and the plan carries the row policies (PLN-3.1).

## PRM-4 Rules of the document

- **PRM-4.1** **One entry per dataset.** A dataset named twice in `datasets` is `EPRM-06`, located at the second entry; a name that is not a dataset of the loaded model is `EPRM-07`.
- **PRM-4.2** **A condition needs access.** A `row_access` entry whose `roles` name a role that the dataset's `access` does not name (mode `roles`) is `EPRM-08`, located at that entry, naming the role.
- **PRM-4.3** **No role-scoped policy on an open dataset.** On a dataset whose `access` mode is `authenticated`, a `row_access` entry with `roles` is `EPRM-09`; policies without `roles` are allowed and apply to everyone.
- **PRM-4.4** **No silent opening through a relationship.** Let D' be a dataset with a role-scoped policy. A dataset D that reaches D' through usable many-to-one relationships (E4-6.5, cycles cut as in E4-6.5b) has `access` mode `roles` (`EPRM-10` otherwise, located at the `access` of D), and every role that D's `access` names is named by the `access` of D' (`EPRM-11` otherwise, located at the `access` of D, naming the role and D'). A role therefore never sees the rows of D in silence when D' limits them.

## PRM-5 Combination by role

With a permissions document, E4-6.2 to E4-6.6 are replaced by these rules; E4-6.1 and E4-6.7 to E4-6.13 apply as written, reading "visible rows" as PRM-5 defines them.

- **PRM-5.1** **The roles that count.** The roles of a user are those of the security context that the document declares (SEC-3.2). A role *grants* a dataset when that dataset's `access` names it, or when the mode is `authenticated`.
- **PRM-5.2** **Rows a role sees.** For a role r that grants a dataset D, `V_r(D)` is the set of rows of D such that:
  1. every policy of D without `roles`, other than those r is exempt from, is TRUE (`R` of E4-6.2, for r alone);
  2. when D has policies listing r, other than those r is exempt from, at least one of them is TRUE; when it has none, this step holds (an access without a condition grants every row);
  3. along each usable many-to-one relationship from D to a dataset D' that has row policies or reaches one, the row satisfies E4-6.5a against `V_r(D')` (E4-6.5b and E4-6.6 apply).
  For a role that does not grant D, `V_r(D)` is needed only in step 3 of another dataset, and is computed by steps 1 and 3 alone: PRM-4.4 ensures that such a D, and every dataset it reaches, has no role-scoped policy.
- **PRM-5.3** **Rows a user sees.** The visible rows of D for a user are the union of `V_r(D)` over the user's roles that grant D. A user with no such role sees no rows of D, by a false predicate, never by an error (E4-6.4).
- **PRM-5.4** **Exemption.** `exempt_roles` removes a policy for the listed role only, inside `V_r`. A role exempt from every policy of D that lists it is not thereby granted D: only `access` grants.
- **PRM-5.5** **Fields.** A user may read a restricted field of D (SCY-3.1, SCY-3.1a, SCY-5.1.8), and a metric whose restriction comes from it (E2-4.3), only if **every** role of the user that grants D is in that restriction; otherwise it is not authorized (E2-4.2, E2-4.4). The audit entry keeps the rule `field_access:<roles>` (PLN-6.5).
- **PRM-5.6** **Attributes.** A policy is applicable (E4-6.9) when it takes part in `V_r(D)` for a role r of the user; `ESEC-02` follows E4-6.9 over the applicable policies, in the order E4-6.9 gives.
- **PRM-5.7** **Plan.** E4 builds, for each dataset read, the union of PRM-5.3 from row-policy nodes only (E4-6.11): a `RowPolicy` whose predicate is the OR, over the user's granting roles, of each role's conditions on D and of its propagation through `SemiJoin` nodes, one chain per role. Roles whose chains are equal are merged before the plan is built. E5 treats these nodes as E4-6.12 states.

## PRM-6 Moving permissions out of a model

- **PRM-6.1** **Function.** `split_permissions(model document, load options)` loads the model as `migrate` does (MIG-1, no catalog) and returns a split report (`menura.split_report`): the model document without `security_context`, `access` and `row_access`, the equivalent permissions document, and the changes. It is deterministic: the same model gives the same bytes. CLI: `menura split-permissions --model <path> [--load-options <path>]` (ARC-5.10); MCP tool `split_permissions` (ARC-6.7).
- **PRM-6.1a** **Split report.** An output contract, `menura.split_report` 1.0.0 (schema `schemas/split-report.schema.json` and its example, landing with the implementation, WF-6.3a), with `contract`, `contract_version`, `producer` (as PLN-1), `model` (the model document without permissions), `permissions` (the permissions document, `contract_version` `1.0.0`, its `datasets` in model order) and `changes[]`, each `{kind, datasets, roles, object, code}`: `kind` one of PRM-6.2, `datasets` and `roles` the normalized names involved, sorted, `object` the field or metric for `field` (else absent), `code` the error code for `error` (else absent).
- **PRM-6.2** **Changes.** Computed from the definitions alone, without data, each listed once and ordered by dataset, then role names:
  - `combination`: two roles that limit different datasets on a common path of usable many-to-one relationships, so that PRM-5 shows a user holding both fewer rows than E4-6.2 does;
  - `field`: a restricted field, or a metric through it, that a user holding two of the dataset's granting roles reads under SCY-3.1 and no longer reads under PRM-5.5;
  - `error`: a case that the permissions document rejects (PRM-4.3, PRM-4.4), with its code;
  - `filler`: a policy whose condition is `TRUE` and lists roles, kept unchanged but unnecessary under PRM-5.2.
  A model whose permissions break a rule of PRM-4 still gives its report; the document it writes then fails `load` with the codes the report lists.

## PRM-7 Error codes

| Code | Condition |
|---|---|
| `EPRM-01` | The document is not JSON, or fails its JSON Schema |
| `EPRM-02` | Unsupported `contract` or `contract_version` |
| `EPRM-03` | `semantic_model` does not name the loaded semantic model |
| `EPRM-04` | The model contains `security_context`, `access` or `row_access` while a permissions document is passed |
| `EPRM-05` | `grant_authenticated_to_all: true` with a permissions document |
| `EPRM-06` | A dataset named twice in `datasets` |
| `EPRM-07` | A name in `datasets` that is not a dataset of the model |
| `EPRM-08` | A role-scoped policy names a role that the dataset's `access` does not name |
| `EPRM-09` | A role-scoped policy on a dataset with `access` mode `authenticated` |
| `EPRM-10` | A dataset reaching a role-limited dataset has an `access` mode other than `roles` |
| `EPRM-11` | A role of such a dataset is not named by the `access` of the dataset it reaches |

- **PRM-7.1** **Location.** A diagnostic in the permissions document has `location` `null` and an `input_location` (PLN-5.6) with `document` `"permissions"` and the JSON Pointer; `EPRM-04` is located in the model as usual. Every message names roles, datasets and policies only, never an attribute value.

## PRM-8 Cases

Cases live under `conformance/cases/prm/` and run on DuckDB and ClickHouse.

| Case | Rules | Checks |
|---|---|---|
| `prm-union-across-datasets-001` | PRM-5.2, PRM-5.3 | A user in a role limited on Departments (La Paz) and a role limited on Products (Ropa) sees the sales of either, not all |
| `prm-role-without-access-001` | PRM-5.1, PRM-5.3, SEC-3.2 | A role that grants no dataset adds no row; an undeclared role is ignored |
| `prm-access-without-condition-001` | PRM-5.2 | A role with access and no condition sees every row |
| `prm-field-denied-001` | PRM-5.5 | A restricted field one granting role lacks is `E_NAME_NOT_FOUND`, and so is a metric reading it |
| `prm-exemption-001` | PRM-5.4 | An exemption removes a policy for its role only |
| `prm-load-errors-001` to `-011` | PRM-3.2 to PRM-4.4, PRM-7.1 | One case per code of PRM-7, with its location |
| `prm-hash-001` | PRM-3.6, PLN-6.3 | Changing only the permissions document changes `model_hash` and `inputs.permissions`, not the model document |
| `prm-split-001` | PRM-6.1, PRM-6.1a, PRM-6.2 | `split_permissions` of a model with each kind of change; the written pair loads and compiles as PRM-5 states |
