//! Runs a login: passes events to it, and carries out its effects.

use std::{
    os::fd::{AsFd, BorrowedFd},
    process::Child,
    time::{Duration, Instant},
};

use zgreeter_core::{
    config::Config,
    login::{Effect, Event, Login},
    view::{Power, View},
};

use crate::{greetd::Greetd, programs};

/// How often to look whether `systemctl` is done.
const PROGRAM_INTERVAL: Duration = Duration::from_millis(200);

pub struct Greeter {
    greetd: Greetd,
    login: Login,
    changed: bool,
    finished: bool,
    start: Instant,
    /// `systemctl`, until it is done.
    program: Option<Child>,
    trial: bool,
}

impl Greeter {
    pub fn new(config: &Config, greetd: Greetd, trial: bool) -> Result<Self, String> {
        let (login, effects) = Login::new(config, trial);
        let mut greeter = Self {
            greetd,
            login,
            changed: true,
            finished: false,
            start: Instant::now(),
            program: None,
            trial,
        };
        greeter.act(effects)?;
        Ok(greeter)
    }

    #[must_use]
    pub fn view(&self) -> View<'_> {
        self.login.view()
    }

    /// Whether the view can be another one since the last time this was asked.
    pub fn take_changed(&mut self) -> bool {
        std::mem::take(&mut self.changed)
    }

    /// Whether a session is about to start, or a trial is over.
    #[must_use]
    pub fn is_finished(&self) -> bool {
        self.finished
    }

    pub fn handle(&mut self, event: Event) -> Result<(), String> {
        let now = self.start.elapsed().as_millis() as u64;
        let is_due = |deadline| now >= deadline;
        self.changed |= !matches!(event, Event::Tick) || self.login.deadline().is_some_and(is_due);
        let effects = self.login.handle(event, now);
        self.act(effects)
    }

    /// Reads what greetd has sent. Waits if there is nothing.
    pub fn receive(&mut self) -> Result<(), String> {
        for response in self.greetd.receive()? {
            self.handle(Event::Response(response))?;
        }
        Ok(())
    }

    fn act(&mut self, effects: Vec<Effect>) -> Result<(), String> {
        for effect in effects {
            match effect {
                Effect::Send(request) => self.greetd.send(&request)?,
                Effect::Finish => self.finished = true,
                Effect::Power(Power::TextLogin) => {
                    return Err("the text login was asked for".into());
                }
                Effect::Power(power) if self.program.is_none() => {
                    let program = match power {
                        _ if self.trial => Err("this is only a trial".into()),
                        Power::Restart => programs::restart(),
                        _ => programs::shut_down(),
                    };
                    match program {
                        Ok(program) => self.program = Some(program),
                        Err(error) => {
                            eprintln!("zgreeter: {error}");
                            self.handle(Event::PowerFailed)?;
                        }
                    }
                }
                Effect::Power(_) => {}
            }
        }
        Ok(())
    }

    /// Notices when `systemctl` is done.
    pub fn check_program(&mut self) -> Result<(), String> {
        let Some(program) = &mut self.program else {
            return Ok(());
        };
        let failed = match program.try_wait() {
            Ok(None) => return Ok(()),
            Ok(Some(status)) => !status.success(),
            Err(error) => {
                eprintln!("zgreeter: cannot wait for systemctl: {error}");
                true
            }
        };
        self.program = None;
        if failed {
            self.handle(Event::PowerFailed)?;
        }
        Ok(())
    }

    /// When it wants a `Tick`, or to look after `systemctl`.
    #[must_use]
    pub fn deadline(&self, now: Instant) -> Option<Instant> {
        let login = self.login.deadline();
        let login = login.map(|deadline| self.start + Duration::from_millis(deadline));
        let program = self.program.as_ref().map(|_| now + PROGRAM_INTERVAL);
        login.into_iter().chain(program).min()
    }
}

/// To wait for greetd.
impl AsFd for Greeter {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.greetd.as_fd()
    }
}
