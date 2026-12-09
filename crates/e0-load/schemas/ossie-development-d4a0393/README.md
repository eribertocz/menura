# Apache Ossie development-line model schema

`ossie-schema.json` is the structure of reference of the development-line format (OSS-5.1,
MDL-1.1), read with the load option `ossie_format: development`. It is copied byte for byte
from the Apache Ossie repository at the tracked commit (`conformance/ossie/upstream.json`), and
embedded in the compiler at compile time by `src/structure/schema.rs`, which records the same
source.

| | |
|---|---|
| Repository | https://github.com/apache/ossie |
| Commit | `d4a03935ed6a42d964ec9d0c1733201a180030b3` |
| Path | `core-spec/ossie-schema.json` |
| Git blob | `936eb78ae560407475fa2aa229fd9e2eeb6c43ef` |
| License | Apache-2.0 (see `conformance/ossie/LICENSE` and `NOTICE`) |

Never edit this file. A new tracked commit is a new folder, added by the change that adopts it.
