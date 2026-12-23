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
    let builder = thread::Builder::new()
        .name("command".to_owned())
        .stack_size(COMMAND_STACK_BYTES);
    run_on_thread(builder, run)
}

/// Runs `command` on the thread of `builder` and returns its exit status; a panic of that
/// thread continues on the calling thread. When the thread cannot start, `command` runs on the
/// calling thread.
fn run_on_thread(builder: thread::Builder, command: fn() -> ExitCode) -> ExitCode {
    match builder.spawn(command) {
        Ok(handle) => handle
            .join()
            .unwrap_or_else(|panic| std::panic::resume_unwind(panic)),
        Err(_) => command(),
    }
}

#[cfg(test)]
mod tests {
    use std::process::ExitCode;
    use std::thread;

    use super::run_on_thread;

    /// A stack no operating system can reserve: 4 EiB, a multiple of every page size.
    const UNRESERVABLE_STACK_BYTES: usize = 1 << 62;

    fn named(name: &str) -> thread::Builder {
        thread::Builder::new().name(name.to_owned())
    }

    /// Whether the current thread is the one named `command`.
    fn is_command_thread() -> bool {
        thread::current().name() == Some("command")
    }

    /// Status 0 when it runs on the thread named `command`, 1 elsewhere.
    fn on_command_thread() -> ExitCode {
        ExitCode::from(u8::from(!is_command_thread()))
    }

    /// Status 0 when it runs on any thread but the one named `command`, 1 on it.
    fn off_command_thread() -> ExitCode {
        ExitCode::from(u8::from(is_command_thread()))
    }

    fn panicking() -> ExitCode {
        panic!("the command panicked")
    }

    #[test]
    fn ci_3_2_the_command_runs_on_its_own_thread() {
        assert_eq!(
            run_on_thread(named("command"), on_command_thread),
            ExitCode::SUCCESS
        );
    }

    #[test]
    fn ci_3_2_a_thread_that_cannot_start_runs_the_command_on_the_calling_thread() {
        let builder = named("command").stack_size(UNRESERVABLE_STACK_BYTES);
        assert_eq!(
            run_on_thread(builder, off_command_thread),
            ExitCode::SUCCESS
        );
    }

    #[test]
    fn ci_3_2_a_panic_of_the_command_thread_continues_on_the_calling_thread() {
        let outcome = std::panic::catch_unwind(|| run_on_thread(named("command"), panicking));
        let payload = outcome.expect_err("the panic continues");
        assert_eq!(
            payload.downcast_ref::<&str>(),
            Some(&"the command panicked")
        );
    }
}
