//! A login screen for greetd. See docs/architecture.md.
#![forbid(unsafe_code)]

use std::{
    os::fd::AsFd,
    process::ExitCode,
    time::{Duration, Instant},
};

use rustix::{
    event::{PollFd, PollFlags, Timespec, poll},
    io::Errno,
    process::{DumpableBehavior, Resource, Rlimit, set_dumpable_behavior, setrlimit},
};
use wayland_client::{Connection, EventQueue, backend::WaylandError};
use zgreeter::{
    display::{Display, until_next_minute},
    greetd::{self, Greetd},
    greeter::Greeter,
    mode::Screens,
    window::App,
};
use zgreeter_core::{config::Config, login::Event};

const CONFIG: &str = "/etc/greetd/zgreeter.toml";
/// How long the screen may take to change its mode.
const MODE_PATIENCE: Duration = Duration::from_secs(3);
/// How long until something has to be on the screen. After that, tuigreet is better.
const WINDOW_PATIENCE: Duration = Duration::from_secs(10);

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
    protect_memory()?;
    let text = std::fs::read_to_string(CONFIG).map_err(|error| format!("{CONFIG}: {error}"))?;
    let config = Config::parse(&text).map_err(|error| format!("{CONFIG}: {error}"))?;
    let mut greeter = Greeter::new(&config, Greetd::connect()?, trial)?;
    let (connection, mut queue, mut app) = App::connect(Screens::new(config.mode))?;
    let handle = queue.handle();
    let mut display = Display::new(config);
    let start = Instant::now();

    while !greeter.is_finished() {
        queue.dispatch_pending(&mut app).map_err(lost)?;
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
            app.open(&handle)?;
        }
        if !display.visible && now >= start + WINDOW_PATIENCE {
            return Err("nothing could be shown in time".into());
        }

        for event in std::mem::take(&mut app.events) {
            greeter.handle(event)?;
        }
        if let Some(key) = app.keyboard.repeated(now) {
            greeter.handle(Event::Key(key))?;
        }
        let click = app.mouse.click.take();
        if let Some(key) = click.and_then(|place| display.key_at(place, &greeter.view())) {
            greeter.handle(Event::Key(key))?;
        }
        greeter.check_program()?;
        greeter.handle(Event::Tick)?;
        // A trial ends by itself, and nothing wakes it up again.
        if greeter.is_finished() {
            break;
        }

        let changed = greeter.take_changed();
        display.show(&mut app, &greeter.view(), changed, &handle)?;

        let deadlines = [
            (!app.screens.settled()).then_some(start + MODE_PATIENCE),
            (!display.visible).then_some(start + WINDOW_PATIENCE),
            app.keyboard.deadline(),
            greeter.deadline(now),
        ];
        let limit = deadlines
            .into_iter()
            .flatten()
            .map(|at| at.saturating_duration_since(now))
            .fold(until_next_minute(), Duration::min);
        if wait(&connection, &queue, &greeter, limit)? {
            greeter.receive()?;
        }
    }
    Ok(())
}

/// A crash must not write the password to a file, and nothing else that runs as this user may
/// look into this process.
fn protect_memory() -> Result<(), String> {
    set_dumpable_behavior(DumpableBehavior::NotDumpable).map_err(|error| error.to_string())?;
    let none = Rlimit {
        current: Some(0),
        maximum: Some(0),
    };
    setrlimit(Resource::Core, none).map_err(|error| error.to_string())
}

/// Waits for the compositor, for greetd, or until the time is over. Reads what the compositor
/// has sent, and returns whether greetd has sent something.
fn wait(
    connection: &Connection,
    queue: &EventQueue<App>,
    greetd: &impl AsFd,
    limit: Duration,
) -> Result<bool, String> {
    // Events that are already here come first, so this can refuse.
    let Some(guard) = queue.prepare_read() else {
        return Ok(false);
    };
    // If the compositor is busy, it gets the rest the next time.
    unless_busy(connection.flush())?;

    // One more, so that the time has really come when it wakes up.
    let limit = limit + Duration::from_millis(1);
    let timeout = Timespec {
        tv_sec: i64::try_from(limit.as_secs()).unwrap_or(i64::MAX),
        tv_nsec: limit.subsec_nanos().into(),
    };
    let (from_compositor, from_greetd) = {
        let wayland = guard.connection_fd();
        let mut files = [
            PollFd::new(&wayland, PollFlags::IN),
            PollFd::from_borrowed_fd(greetd.as_fd(), PollFlags::IN),
        ];
        match poll(&mut files, Some(&timeout)) {
            Ok(_) | Err(Errno::INTR) => {}
            Err(error) => return Err(format!("cannot wait: {error}")),
        }
        let [wayland, greetd] = files.map(|file| !file.revents().is_empty());
        (wayland, greetd)
    };
    if from_compositor {
        unless_busy(guard.read())?;
    }
    Ok(from_greetd)
}

fn unless_busy<T>(result: Result<T, WaylandError>) -> Result<(), String> {
    match result {
        Ok(_) => Ok(()),
        Err(WaylandError::Io(error)) if error.kind() == std::io::ErrorKind::WouldBlock => Ok(()),
        Err(error) => Err(lost(error)),
    }
}

fn lost(error: impl std::fmt::Display) -> String {
    format!("lost the compositor: {error}")
}
