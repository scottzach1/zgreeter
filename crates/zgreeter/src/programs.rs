//! The only place that starts another program.

use std::process::{Child, Command, Stdio};

use zgreeter_core::view::Power;

/// Asks systemd to restart or shut down. logind allows that to whoever is at the machine.
pub fn power(power: Power) -> Result<Child, String> {
    let verb = match power {
        Power::Restart => "reboot",
        Power::ShutDown => "poweroff",
    };
    Command::new("/usr/bin/systemctl")
        .args(["--no-ask-password", verb])
        .stdin(Stdio::null())
        .spawn()
        .map_err(|error| format!("cannot run systemctl: {error}"))
}
