# Changelog

Every version of Menura, newest first. Each section is generated from the Conventional Commits
subjects of the version (`scripts/release/changelog.py`), during the release checklist
(`docs/release-checklist.md`). Versions before 1.6.0 are described by their GitHub releases.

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

