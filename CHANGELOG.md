# Changelog

Every version of Menura, newest first. Each section is generated from the Conventional Commits
subjects of the version (`scripts/release/changelog.py`), during the release checklist
(`docs/release-checklist.md`). Versions before 1.6.0 are described by their GitHub releases.

## [1.8.0] - 2026-12-26

### Added

- **ci**: process rules covered only by declared CI checks or a review-only list (#997) (#1037)
- **e4, security, ci**: iterative E4 walks, reads.rs mutants, checker findings as data (#1014) (#1040)
- **e2, e3, e4, e5**: semi-additive, context and window metrics in SQL queries with a join (#992) (#1052)
- **sql**: SQL-form join forms: USING, commas and parenthesized joins (#995) (#1051)
- **sql**: grouping sets with ROLLUP, CUBE, GROUPING SETS and GROUPING() (#994) (#1056)
- **contracts, core**: every type of the Rust surface is non_exhaustive (#1058) (#1061)
- nested queries: CTEs, derived tables, scalar subqueries and HAVING (SQN) (#1001) (#1057)
- **query**: subtotals in the wide-table form with grouping_sets (#1023) (#1068)
- **sql**: queries without AGG, ordinary aggregates, set operators, DISTINCT and window functions (#1002) (#1071)
- **errors**: Display and Error on every public stage error (#1079) (#1085)
- **ci**: declare the process rules each CI job enforces, Enforces column in CI-2 (#1096) (#1101)

### Fixed

- generated-inputs on main: ClickHouse decimal-list binding and row policies over unusable fields (#1107) (#1114)

### Specification

- hand-over after 1.7.0; one session per job and read-only subagents (#1032) (#1033)
- the Nucifraga plan in the roadmap rows (#1034) (#1035)
- the dialect-neutral generator crate of E6 (#810) (#1039)
- a semi-additive metric reads its over and entity (#1044) (#1045)
- the result_schema role of grouping items (#1048) (#1049)
- special metrics keep their lineage in a query with a join (#1050) (#1053)
- Apache Ossie a04 moves to the 1.9.0 row (#1054) (#1055)
- an extensible Rust surface; describe additivity moves to 1.9.0 (#1059) (#1060)
- the grouping output in the JSON result binding (#1062) (#1063)
- CON-6.6a is covered; drop its exemption (#1066) (#1067)
- the SQJ and SQN rules of #992, #995 and #1001 are covered (#1069) (#1070)
- no alias needed on the items of a set operand after the first (#1073) (#1074)
- the SQG-9 and QRY-4.7 rules of #1023 are covered (#1075) (#1076)
- the SQN and E4-3.19 to E4-3.21 rules of #1002 are covered (#1077) (#1078)
- permissions apart from the model, combined by role (#1089) (#1090)
- exemptions quote their clause, deferral lines, CS-2.6h list corrected (#1097) (#1098)
- the gate of the 1.8.0 coverage rules, spec/review-only.txt (#1103) (#1105)
- a row policy that reads an unusable field makes its dataset unusable (#1109) (#1110)
- release of 1.8.0, Apache Ossie f756246, nothing pending at the tag (#1115) (#1116)

### Maintenance

- **ci**: list the contract paths of #1018 and #1023 (#1036) (#1038)
- **conformance**: what each case asserts, and cases for the observable exemptions (#998) (#1042)
- **ci**: list the SQL-form query example of #1023 (#1064) (#1065)
- one Expression traversal API, the walker copies deleted (#1081) (#1087)
- **e5**: borrow the plan for each rewrite and its explanation (#1080) (#1086)
- **model**: one calendar day and period type, the calendar copies deleted (#1082) (#1088)
- invariants in types: validated plan nodes, non-empty keys, ordered model, typed codes (#1083) (#1091)
- deny the remaining panic lints in library crates, overflow checks (#1084) (#1095)
- **ci**: list the CI catalogue path of #1096 (#1099) (#1100)
- **ossie**: track Apache Ossie f756246 (#1047) (#1108)
- **conformance**: capture the compatibility suite of release 1.7.0 (#1112) (#1113)

### Other

- Shared generator core, structured select items, iterative E6 walks and generated differential testing (#810) (#1043)

## [1.7.0] - 2026-12-23

### Added

- **e0f**: REGEXP_LIKE in the expression subset, DuckDB and ClickHouse (#941) (#955)
- **e4**: row-policy nodes as a distinct plan type, checked after E5 (#942) (#957)
- **benchmarks**: model-size sweep, memory budget, linear load (#944) (#963)
- track Ossie 58478883: table source object, portability ladder (#940) (#973)
- track Apache Ossie 438b953 (validator-only change after 58478883; vendored suites identical) (#1026)
- **e5**: summaries for the branches of a query with a join (#943) (#971)
- **e4, e6**: shared visible rows, short instance names and pruning of carried columns (#945) (#977)
- compatibility and deprecation policy (#938) (#970)
- **qry**: Layer 3 filters list and the SQL and JSON result bindings (#939) (#1012)

### Performance

- index the model once per handle so compile cost depends on the query (R12) (#953) (#1013)

### Specification

- R9 lattice instruction count reported; position of WQRY-03 (#974) (#975)
- R11 budget of the lattice counts its load diagnostics (#978) (#979)
- remove the coverage exemptions of #940 and #943 (#980) (#981)
- cases set result_binding and expect E_UNSUPPORTED_QUERY on ClickHouse (#982) (#984)
- list properties, coverage and mutants as required checks (#987) (#988)
- R9 counts each call after settling the heap (#986) (#990)
- semi-additive, context and window metrics in SQL queries with a join (#991) (#993)
- 1.8.0 SQL-form grouping sets and join forms (#996) (#999)
- coverage means verification (#807) (#1000)
- the pull-request mutants job mutates the mutation scope only (#1005) (#1006)
- 1.8.0 nested queries chapter (SQN) (#1003) (#1004)
- remove the coverage exemptions covered by #970 (#1009) (#1010)
- remove the coverage exemptions covered by #939 (#1015) (#1016)
- describe states whether each metric adds (#1019) (#1020)
- describe lists desired_direction (#1021) (#1022)
- subtotals in the wide-table form (#1024) (#1025)
- remove the remaining coverage exemptions of #939 (#1027) (#1028)
- 1.7.0 tracks Apache Ossie 438b953 (#1029) (#1030)

### Maintenance

- **spec**: hand-over after 1.6.0 (#914) (#915)
- **spec**: plan 1.10.0 as the integral review in six areas (#922) (#928)
- **spec**: add the Apache Ossie 100% area to 1.10.0 (#931) (#932)
- **spec**: plan 1.7.0 as Apache Ossie first, without new extensions (#933) (#934)
- **spec**: always the latest Apache Ossie and a whole-repository inventory (#936) (#937)
- **spec**: specify 1.7.0 in five areas, Apache Ossie first (#949)
- **spec**: policy check after constant folding and E4-6.10 under no grant (#950) (#951)
- **contracts**: take contract versions from the published schemas (#938) (#956)
- **spec**: publish compile error 1.3.0 with removal (#961) (#962)
- **spec**: RE2 forms of the pinned engines, folded summary chain, 1.7.0 issue list (#959) (#960)
- **spec**: location column at the end of the text, excused captured outputs (#964) (#965)
- **spec**: remove the row-policy node coverage exemptions (#966) (#967)
- **spec**: CI-7 jobs count as catalogued until CI-7.6 lists them (#968) (#969)
- property tests and fuzz targets (#946) (#972)
- coverage floors and mutation testing (#947) (#976)

## [1.6.2] - 2026-12-21

### Fixed

- **ci**: pin ornis 0.1.1 for the delivery check (#918)

## [1.6.1] - 2026-12-21

### Fixed

- **ci**: accept every static wording of file in the release check (#916)
- **ci**: extract the whole ornis archive for the delivery check (#916)

## [1.6.0] - 2026-12-21

### Added

- filter terms in the compiled plan (#869) (#876)
- **e1**: NULL placement follows the direction; ClickHouse 26.3.80.13 (#881) (#890)
- **conformance-runner**: check fixed_in versions against the roadmap (#900) (#902)
- **ci**: required checks, catalogue check, rule classes from the specification, Linux aarch64 digests (#903) (#905)

### Specification

- plan Ceyx chart and statement requests in the roadmap (#776) (#777)
- **decisions**: record the ontology direction (#844) (#845)
- **roadmap**: tentative versions for the ontology and its prerequisites (#846) (#847)
- **roadmap**: read and record the neighbors' published versions (#848) (#849)
- **roadmap**: read the request issue and the dependency board at session start (#851) (#852)
- **ci**: shared runners rules CI-6 (#853) (#854)
- **ci**: remove the CI-6 exemptions now cited by the workflows (#857) (#858)
- **workflow**: issue sizing, one area per issue (#859) (#860)
- **roadmap**: five-day version cycle, 1.6.0 on 2026-12-25 (#861) (#862)
- attach wheels, CLI binaries, checksums, SBOM and provenance to each release (#775)
- **plan**: filter terms in the compiled plan, and the 1.6.0 areas (#865) (#866)
- **e1**: default NULL placement follows Apache Ossie (#867) (#870)
- **plan**: settle three filter-term cases (#871) (#872)
- **workflow**: version hand-over, one hand-over and one recipe (#850) (#874)
- **coverage**: PLN-9 is covered by the filter-terms tests (#869) (#878)
- Layer 2 joins in the SQL form, 1.6.0 (#759) (#762)
- **ossie**: track the Apache Ossie development line at c964cb7 (#736) (#883)
- **security**: threat model and security release policy (#799) (#885)
- **ci**: name the archive notices file NOTICES, as C6 requires (#886) (#887)
- SQJ-4.2 reads relationships as stored; DEV-11 for the object source (#891, #884) (#892)
- **coverage**: defer SQJ-7.5 to 1.7.0 (#893) (#895)
- remove the ARC-5.11 coverage exemption (#898) (#899)
- resolve three contradictions and require real fixed_in versions (#805) (#901)
- the specification owns its checks (#801) (#904)

### Maintenance

- shared runners, skip build jobs on text-only changes and order platforms (#855) (#856)
- **conformance**: track the Apache Ossie development line at c964cb7 (#736) (#889)
- **release**: pin the SHA-256 of ornis-delivery 0.1.0 (#906) (#907)
- **spec**: move #800 from 1.6.0 to 1.7.0 (#908) (#909)
- **spec**: 1.6.0 coverage gate and #903 exemptions removed (#910) (#911)

### Other

- 1.6.0: quality checks (contract change check and code hygiene) (#864) (#873)
- 1.6.0: release for users (CI-5, --version, JSON Lines stderr) (#880) (#896)
- 1.6.0: Layer 2 joins in the SQL form (SQJ) (#879) (#897)

