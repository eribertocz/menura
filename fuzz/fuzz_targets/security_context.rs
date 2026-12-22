//! The fuzz target `security-context` (T11): see [`menura_fuzz::Target::SecurityContext`]. A returned
//! `E_INTERNAL` ends the run as a failure, like an abort (T12).

#![no_main]
#![forbid(unsafe_code)]
#![allow(
    clippy::disallowed_types,
    reason = "A2 does not apply to test tooling: libFuzzer's `fuzz_target!` can write the input \
              it debugs to a file"
)]

use libfuzzer_sys::fuzz_target;
use menura_fuzz::{Target, run};

fuzz_target!(|data: &[u8]| {
    if let Err(failure) = run(Target::SecurityContext, data) {
        // The input is never printed (CI-7.4); only the failing function is.
        #[allow(
            clippy::panic,
            reason = "T12: libFuzzer records a failing input by its abort"
        )]
        {
            panic!("{failure}");
        }
    }
});
