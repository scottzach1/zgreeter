//! A login screen for greetd. See docs/architecture.md.
#![forbid(unsafe_code)]

use std::{
    os::fd::AsFd as _,
    process::{Child, ExitCode},
    time::{Duration, Instant},
};

use jiff::ZonedDateTime;
use rustix::{
    event::{PollFd, PollFlags, Timespec, poll},
    io::Errno,
    process::{DumpableBehavior, Resource, Rlimit, set_dumpable_behavior, setrlimit},
};
use wayland_client::backend::WaylandError;
use zgreeter::{
    draw::Canvas,
    greetd::{self, Greetd},
    mode::Screens,
    programs,
    scene::Scene,
    window::App,
};
use zgreeter_core::{
    config::Config,
    login::{Effect, Event, Key, Login},
    view::Power,
};

const CONFIG: &str = "/etc/greetd/zgreeter.toml";
/// How long the screen may take to change its mode.
const MODE_PATIENCE: Duration = Duration::from_secs(3);
/// How long until something has to be on the screen. After that, tuigreet is better.
const WINDOW_PATIENCE: Duration = Duration::from_secs(10);
/// How often to look whether `systemctl` is done.
const PROGRAM_INTERVAL: Duration = Duration::from_millis(200);

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    let result = match arguments.as_slice() {
        [] => run(false),
        ["--trial"] => run(true),
        ["--cancel"] => greetd::cancel(),
        _ => Err("usage: zgreeter [--trial | --cancel]".into()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("zgreeter: {error}");
            ExitCode::FAILURE
        }
    }
}

/// Ends without an error only once greetd has a session to start, or a trial is over.
/// In a trial, the right password only shows a text, and nothing restarts.
fn run(trial: bool) -> Result<(), String> {
    // A crash must not write the password to a file, and nothing else that runs as this user
    // may look into this process.
    set_dumpable_behavior(DumpableBehavior::NotDumpable).map_err(|error| error.to_string())?;
    let none = Rlimit {
        current: Some(0),
        maximum: Some(0),
    };
    setrlimit(Resource::Core, none).map_err(|error| error.to_string())?;

    let text = std::fs::read_to_string(CONFIG).map_err(|error| format!("{CONFIG}: {error}"))?;
    let config = Config::parse(&text).map_err(|error| format!("{CONFIG}: {error}"))?;
    let mut greetd = Greetd::connect()?;
    let (login, effects) = Login::new(&config, trial);
    let mut greeter = Greeter {
        login,
        start: Instant::now(),
        program: None,
        trial,
        changed: true,
        finished: false,
    };
    greeter.act(effects, &mut greetd)?;

    let screens = Screens::new(config.mode);
    let (connection, mut queue, globals, mut app) = App::connect(screens)?;
    let handle = queue.handle();
    let start = Instant::now();
    let mut scene: Option<(Scene, Canvas)> = None;
    // The time on the screen, or none if something else has changed too.
    let mut shown: Option<String> = None;
    let mut visible = false;
    // What the mouse is over.
    let mut hover: Option<Key> = None;

    while !greeter.finished {
        queue
            .dispatch_pending(&mut app)
            .map_err(|error| format!("lost the compositor: {error}"))?;
        if let Some(error) = app.error.take() {
            return Err(error);
        }
        if app.closed {
            return Err("the compositor closed the window".into());
        }

        let now = Instant::now();
        if !app.screens.settled() && now >= start + MODE_PATIENCE {
            app.screens.give_up("the compositor did not answer in time");
        }
        if app.screens.settled() && !app.is_open() {
            app.open(&globals, &handle)?;
        }
        if !visible && now >= start + WINDOW_PATIENCE {
            return Err("nothing could be shown in time".into());
        }

        for event in std::mem::take(&mut app.events) {
            greeter.handle(event, &mut greetd)?;
        }
        if let Some(key) = app.keyboard.repeated(now) {
            greeter.handle(Event::Key(key), &mut greetd)?;
        }
        if let Some((scene, _)) = &scene {
            if let Some(place) = app.mouse.click.take()
                && let Some(key) = scene.key_at(place, &greeter.login.view())
            {
                greeter.handle(Event::Key(key), &mut greetd)?;
            }
            let over = app
                .mouse
                .place
                .and_then(|place| scene.key_at(place, &greeter.login.view()));
            greeter.changed |= over != hover;
            hover = over;
        }
        greeter.check_program(&mut greetd)?;
        greeter.handle(Event::Tick, &mut greetd)?;

        if let Some(size) = app.size {
            let fits = |canvas: &Canvas| (canvas.width, canvas.height) == size;
            if !scene.as_ref().is_some_and(|(_, canvas)| fits(canvas)) {
                let new = Scene::new(config.clone(), size, |error| eprintln!("zgreeter: {error}"));
                let canvas = new.canvas();
                scene = Some((new, canvas));
                shown = None;
            }
            if let Some((scene, canvas)) = &mut scene {
                let clock = ZonedDateTime::now().strftime("%H:%M").to_string();
                if shown.as_ref() != Some(&clock) || greeter.changed {
                    scene.draw(canvas, &greeter.login.view(), &clock, hover);
                    // Otherwise it tries again once a buffer is free, which is an event.
                    if app.show(canvas, &scene.areas(), &handle)? {
                        shown = Some(clock);
                        greeter.changed = false;
                        visible = true;
                    }
                }
            }
        }

        let mut wait = until_next_minute();
        let mut wake = |at: Instant| wait = wait.min(at.saturating_duration_since(now));
        if !app.screens.settled() {
            wake(start + MODE_PATIENCE);
        }
        if !visible {
            wake(start + WINDOW_PATIENCE);
        }
        if greeter.program.is_some() {
            wake(now + PROGRAM_INTERVAL);
        }
        app.keyboard.deadline().into_iter().for_each(&mut wake);
        greeter.deadline().into_iter().for_each(&mut wake);

        // Events that are already here come first, so `prepare_read` can refuse.
        let Some(guard) = queue.prepare_read() else {
            continue;
        };
        match connection.flush() {
            Ok(()) => {}
            // It is busy, and gets the rest the next time.
            Err(WaylandError::Io(error)) if error.kind() == std::io::ErrorKind::WouldBlock => {}
            Err(error) => return Err(format!("lost the compositor: {error}")),
        }
        let (from_compositor, from_greetd) = {
            let wayland = guard.connection_fd();
            let mut files = [
                PollFd::new(&wayland, PollFlags::IN),
                PollFd::from_borrowed_fd(greetd.as_fd(), PollFlags::IN),
            ];
            // One more, so that the time has really come when it wakes up.
            let wait = wait + Duration::from_millis(1);
            let timeout = Timespec {
                tv_sec: i64::try_from(wait.as_secs()).unwrap_or(i64::MAX),
                tv_nsec: wait.subsec_nanos().into(),
            };
            match poll(&mut files, Some(&timeout)) {
                Ok(_) | Err(Errno::INTR) => {}
                Err(error) => return Err(format!("cannot wait: {error}")),
            }
            (
                !files[0].revents().is_empty(),
                !files[1].revents().is_empty(),
            )
        };
        if from_compositor {
            match guard.read() {
                Ok(_) => {}
                Err(WaylandError::Io(error)) if error.kind() == std::io::ErrorKind::WouldBlock => {}
                Err(error) => return Err(format!("lost the compositor: {error}")),
            }
        } else {
            drop(guard);
        }
        if from_greetd {
            for response in greetd.receive()? {
                greeter.handle(Event::Response(response), &mut greetd)?;
            }
        }
    }
    Ok(())
}

struct Greeter {
    login: Login,
    start: Instant,
    /// `systemctl`, until it is done.
    program: Option<Child>,
    trial: bool,
    /// Since it was last drawn.
    changed: bool,
    finished: bool,
}

impl Greeter {
    fn handle(&mut self, event: Event, greetd: &mut Greetd) -> Result<(), String> {
        let now = self.start.elapsed().as_millis() as u64;
        self.changed |= !matches!(event, Event::Tick)
            || self
                .login
                .deadline()
                .is_some_and(|deadline| now >= deadline);
        let effects = self.login.handle(event, now);
        self.act(effects, greetd)
    }

    fn act(&mut self, effects: Vec<Effect>, greetd: &mut Greetd) -> Result<(), String> {
        for effect in effects {
            match effect {
                Effect::Send(request) => greetd.send(&request)?,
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
                            self.handle(Event::PowerFailed, greetd)?;
                        }
                    }
                }
                Effect::Power(_) => {}
            }
        }
        Ok(())
    }

    fn check_program(&mut self, greetd: &mut Greetd) -> Result<(), String> {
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
            self.handle(Event::PowerFailed, greetd)?;
        }
        Ok(())
    }

    fn deadline(&self) -> Option<Instant> {
        let deadline = self.login.deadline()?;
        Some(self.start + Duration::from_millis(deadline))
    }
}

fn until_next_minute() -> Duration {
    let second = u64::try_from(ZonedDateTime::now().second()).unwrap_or_default();
    Duration::from_secs(60_u64.saturating_sub(second).max(1))
}
