//! The shell of the user, for terminals.

use std::{collections::HashMap, env, path::Path};

use rustix::termios::tcgetpgrp;
use rusty_app::terminals::{IsBusy, Pty, Shell};

/// The one the user chose, or `otherwise`. It reads the same files as in every other terminal.
///
/// An app that was started from the desktop does not know the language of the user. Without `letters`, programs show only
/// English ones.
pub fn of_the_user(otherwise: &str, letters: &str) -> Shell {
    let chosen = env::var("SHELL").ok();
    let chosen = chosen.filter(|shell| Path::new(shell).is_file());
    let knows_letters = ["LC_ALL", "LC_CTYPE", "LANG"].map(env::var_os);
    let environment = if knows_letters.iter().any(Option::is_some) {
        HashMap::new()
    } else {
        HashMap::from([("LC_CTYPE".into(), letters.into())])
    };
    Shell {
        program: chosen.unwrap_or_else(|| otherwise.into()),
        arguments: vec!["-l".into()],
        environment,
    }
}

/// A shell puts each program in front of itself while it runs.
pub fn is_busy(terminal: &Pty) -> IsBusy {
    let shell = i32::try_from(terminal.child().id()).ok();
    let Ok(terminal) = terminal.file().try_clone() else {
        // Then nobody can know, and the user is not asked for nothing.
        return Box::new(|| false);
    };
    Box::new(move || {
        let in_front = tcgetpgrp(&terminal).ok();
        in_front.is_some_and(|program| Some(program.as_raw_nonzero().get()) != shell)
    })
}

#[cfg(test)]
mod tests {
    use std::{sync::Arc, thread::sleep, time::Duration};

    use rusty_app::terminals::{Size, Terminals};

    use crate::this_computer;

    #[test]
    fn a_running_program_is_noticed() {
        let terminals = Terminals::new(Arc::clone(&this_computer()));
        let size = Size {
            columns: 80,
            lines: 20,
        };
        let terminal = terminals.open("/".as_ref(), size).unwrap();
        let until = |is_so: &dyn Fn() -> bool| {
            let is_so = |_| {
                sleep(Duration::from_millis(10));
                is_so()
            };
            assert!((0..2000).any(is_so));
        };
        // The files of the user's shell may run programs first. So this waits for one that has none.
        terminal.write("exec /bin/sh\recho rea''dy\r");
        until(&|| {
            let screen = terminal.screen();
            screen.lines.iter().flatten().any(|run| run.text == "ready")
        });
        until(&|| !terminal.is_busy());
        terminal.write("sleep 1000\r");
        until(&|| terminal.is_busy());
        terminal.write("\x03");
        until(&|| !terminal.is_busy());
    }
}
