//! The only place that starts another program.

use std::process::{Child, Command, Stdio};

// logind allows both to whoever is at the machine.

pub fn restart() -> Result<Child, String> {
    systemctl("reboot")
}

pub fn shut_down() -> Result<Child, String> {
    systemctl("poweroff")
}

fn systemctl(verb: &str) -> Result<Child, String> {
    Command::new("/usr/bin/systemctl")
        .args(["--no-ask-password", verb])
        .stdin(Stdio::null())
        .spawn()
        .map_err(|error| format!("cannot run systemctl: {error}"))
}
