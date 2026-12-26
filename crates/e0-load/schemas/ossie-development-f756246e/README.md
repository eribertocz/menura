# Apache Ossie development-line model schema

`ossie-schema.json` is the structure of reference of the development-line format (OSS-5.1,
MDL-1.1), read with the load option `ossie_format: development`. It is copied byte for byte
from the Apache Ossie repository at the tracked commit (`conformance/ossie/upstream.json`), and
embedded in the compiler at compile time by `src/structure/schema.rs`, which records the same
source.

| | |
|---|---|
| Repository | https://github.com/apache/ossie |
| Commit | `f756246ede24a68e780c164a0bbe7af6b4b8633c` |
| Path | `core-spec/ossie-schema.json` |
| Git blob | `c3bc165396ea61c2cd44e2a8e723068814760c58` |
| License | Apache-2.0 (see `conformance/ossie/LICENSE` and `NOTICE`) |

Never edit this file. A new tracked commit is a new folder, added by the change that adopts it.
