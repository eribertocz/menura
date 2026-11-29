# Apache Ossie development-line model schema

`ossie-schema.json` is the structure of reference of the development-line format (OSS-5.1,
MDL-1.1), read with the load option `ossie_format: development`. It is copied byte for byte
from the Apache Ossie repository at the tracked commit (`conformance/ossie/upstream.json`), and
embedded in the compiler at compile time by `src/structure/schema.rs`, which records the same
source.

| | |
|---|---|
| Repository | https://github.com/apache/ossie |
| Commit | `4d70c2a1e8ad6675fa8d0819a7c8bf061997e3d1` |
| Path | `core-spec/ossie-schema.json` |
| Git blob | `8c9b934034358e203825af8827657fab20c25855` |
| License | Apache-2.0 (see `conformance/ossie/LICENSE` and `NOTICE`) |

Never edit this file. A new tracked commit is a new folder, added by the change that adopts it.
