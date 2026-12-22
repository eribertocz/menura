//! The thread a command runs on: the main thread's stack is set by the platform (1 MiB on
//! Windows), too small for a model at the nesting bound of E0A-2.4 in a debug build, so the
//! command runs on a thread whose stack size is set here, the same on every platform (CI-3.2).

use std::process::ExitCode;
use std::thread;

use crate::run::run;

/// The stack of the command thread: 8 MiB. A debug build reading a model nested 255 levels
/// deep (E0A-2.4) needs about 0.9 MiB on Linux; 8 MiB, the usual main-thread stack of Linux,
/// leaves room for the larger frames of other platforms and compilers.
const COMMAND_STACK_BYTES: usize = 8 * 1024 * 1024;

/// Runs the command line on a thread with [`COMMAND_STACK_BYTES`] of stack and returns its exit
/// status unchanged. A panic of the command thread continues on the main thread, as if the
/// command had run there. When the operating system cannot start the thread, the command runs
/// on the main thread.
pub(crate) fn run_on_command_thread() -> ExitCode {
    let command = thread::Builder::new()
        .name("command".to_owned())
        .stack_size(COMMAND_STACK_BYTES)
        .spawn(run);
    match command {
        Ok(command) => command
            .join()
            .unwrap_or_else(|panic| std::panic::resume_unwind(panic)),
        Err(_) => run(),
    }
}
