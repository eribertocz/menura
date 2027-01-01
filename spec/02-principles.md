# 2. Principles

| ID | Principle | Rule |
|---|---|---|
| P1 | Correct or error | If the compiler cannot prove an answer is correct, it MUST return an error. |
| P2 | Pure function | Compilation MUST NOT perform I/O, read clocks, or access the network. |
| P3 | Deterministic | Identical inputs MUST produce byte-identical outputs. |
| P4 | Standards at the edges | Inputs and outputs MUST use open standards (Apache Ossie, JSON Schema, SQL, Apache Arrow downstream). |
| P5 | Neutral plan | The internal plan MUST be independent of any SQL dialect until generation. |
| P6 | Early errors | Every error MUST be raised at the earliest stage that can detect it. |
| P7 | Explainable | Every plan MUST carry an explanation of each choice made. |
| P8 | Independent stages | Each stage MUST have a defined input and output and be testable alone. |
| P9 | Deny by default | Access requires explicit authorization, followed by row-level rules. Absence of a rule never grants access. |
| P10 | Apache Ossie first | The latest official Apache Ossie release is normative for the model; parts no release contains yet follow the tracked development commit (section 4.1). What Apache Ossie specifies is supported natively and in full: a model or query it defines is accepted, with its meaning. A custom extension (section 4.3) covers only what Apache Ossie does not specify, is avoided whenever the standard can answer the need, and enters a version only when the maintainer approves that extension by its name. A deviation (section 4.6) may only reject what Apache Ossie leaves undefined or ambiguous, or add security it does not define; every other deviation is removed in the version the roadmap names. |
| P11 | Compatibility by major version | What a release accepts keeps working until the next major version, with a warning that names the new form; only a major version removes it, and then all its code goes (CON-6.1 to CON-6.1b, roadmap 7.2a rule 8, decision 0010). User data is never lost by an upgrade, and a contract another project reads never breaks without a new version of that contract and prior notice. |
