//! When the graphics card cannot be had. Within seconds of another game's end the driver may say that the device is lost
//! before it was ever given (Xid 13, three times on 29 December 2026), and the engine then falls over in its first second,
//! without a word. Nothing has been drawn or loaded by then, so the program simply takes its own place once more, twice at
//! most, and then says so. Every try is in the log and in `starts.log`.

use std::panic::PanicHookInfo;
use std::time::Duration;

/// How often it has begun again already.
const TRY: &str = "MINDTIDE_AGAIN";
/// `MINDTIDE_NO_CARD=1` lets the first start fail as it did then, 3 all of them.
const FORCED: &str = "MINDTIDE_NO_CARD";
const MOST: u32 = 2;
const WAIT: Duration = Duration::from_secs(2);

fn number(name: &str) -> u32 {
    std::env::var(name).ok().and_then(|n| n.parse().ok()).unwrap_or(0)
}

/// Whether these are the words with which the engine falls over because no device was given.
fn no_device(words: &str) -> bool {
    words.contains("RequestDeviceError") && words.contains("Lost")
}

fn words(info: &PanicHookInfo) -> String {
    let said = info.payload();
    said.downcast_ref::<String>().cloned().or_else(|| said.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default()
}

/// To be called first of all.
pub fn if_there_is_no_card() {
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        before(info);
        if no_device(&words(info)) {
            begin_again(number(TRY));
        }
    }));
    if number(TRY) < number(FORCED) {
        panic!("called `Result::unwrap()` on an `Err` value: RequestDeviceError {{ inner: Core(Device(Lost)) }} (as {FORCED} wants it)");
    }
}

fn begin_again(tries: u32) {
    let say = |line: &str| {
        eprintln!("{line}");
        crate::journal::at_once(line);
    };
    if tries < MOST {
        say(&format!("the graphics card could not be had: beginning again in {} s, for the {} time", WAIT.as_secs(), ["first", "second"][tries as usize]));
        std::thread::sleep(WAIT);
        if let Ok(program) = std::env::current_exe() {
            let mut next = std::process::Command::new(program);
            next.args(std::env::args_os().skip(1)).env(TRY, (tries + 1).to_string());
            say(&format!("it could not begin again: {}", take_our_place(&mut next)));
        }
    } else {
        say(&format!("the graphics card could not be had, {} starts in a row", tries + 1));
    }
    let told = "The graphics card did not answer. Please start the game again in a moment; if that does not help, restart the computer.";
    eprintln!("{told}");
    if cfg!(target_os = "linux") && !crate::ui::unattended() {
        _ = std::process::Command::new("notify-send").args(["-a", "Sourdough", "-u", "critical", "Sourdough could not start", told]).status();
    }
    std::process::exit(1);
}

/// Comes back only if it could not be done.
#[cfg(unix)]
fn take_our_place(next: &mut std::process::Command) -> std::io::Error {
    std::os::unix::process::CommandExt::exec(next)
}

/// Windows has no way to become another program: it runs beside this one, which ends as that one does.
#[cfg(not(unix))]
fn take_our_place(next: &mut std::process::Command) -> std::io::Error {
    match next.status() {
        Ok(ended) => std::process::exit(ended.code().unwrap_or(1)),
        Err(failed) => failed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_lost_device_begins_again() {
        // As it stood in the log at 15:22.
        assert!(no_device("called `Result::unwrap()` on an `Err` value: RequestDeviceError { inner: Core(Device(Lost)) }"));
        assert!(!no_device("called `Result::unwrap()` on an `Err` value: RequestDeviceError { inner: Core(LimitsExceeded) }"));
        assert!(!no_device("index out of bounds: the len is 3 but the index is 3"));
    }
}
