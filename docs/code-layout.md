# Code layout

**Status:** proposed in #1, and built. [Architecture](architecture.md) says what the parts do and why.
This says where the code goes, what passes between the parts, and the order of work.

## Files

```
crates/core/src/          no Wayland, sockets, files, processes or clock
  config.rs               Config, and reading it from TOML
  message.rs              Request and Response, as greetd-ipc(7) has them
  secret.rs               Secret: the password
  login.rs                Login: from events to effects
  view.rs                 View: all that the drawing code may know
  layout.rs               where everything goes, and hyprlock's numbers

crates/zgreeter/src/
  main.rs                 arguments, the main loop, carrying out effects
  draw.rs                 Canvas: blending, blur, text, rounded boxes
  scene.rs                the login screen
  window.rs               the surface and its buffers
  keyboard.rs             xkbcommon, repeating
  mode.rs                 the screen mode
  greetd.rs               the socket
  programs.rs             the only place that starts programs

crates/zgreeter/examples/ picture: every state as a PNG
dist/                     what is installed: zgreeter-session and the configs. And zgreeter-trial
dev/headless.sh           the whole program with the real greetd, in containers
```

## Types that hold it together

```rust
// core::login
enum Event { Key(Key), CapsLock(bool), Response(Response), PowerFailed, Tick }
enum Key { Letter(char), Backspace, Clear, Enter, Power(Power) }
enum Effect {
    Send(Request),
    Finish,                         // the session is scheduled, so exit
    Power(Power),
}
impl Login {
    fn handle(&mut self, event: Event, now: u64) -> Vec<Effect>;     // milliseconds
    fn deadline(&self) -> Option<u64>;
    fn view(&self) -> View<'_>;
}

// core::view. The length of a secret, but not the secret.
struct View<'a> { state: BoxState, content: Content<'a>, message: &'a str, power: Option<Power> }
enum BoxState { Ready, Checking, Failed }
enum Content<'a> { Prompt(&'a str), Dots(usize), Text(&'a str) }

// core::secret. No Debug, Clone or Display.
struct Secret { bytes: Box<[u8; 1024]>, length: usize }
```

`Request` writes itself into a buffer that is large enough from the start and is overwritten
afterwards, so that the message to greetd leaves nothing behind either.

## Errors

Functions return `Result<_, String>` with a message for the log, as in zbspwm. An error that
reaches `main` ends the program with 1, and tuigreet takes over.

## Order of work

Each line is a pull request. They are reviewed and merged one after the other.

| Pull request | Issues | Works afterwards |
|---|---|---|
| Checks, rules and CI | #2 | `dev/check.sh` |
| Config, layout and drawing | #3, #4 | Pictures of every state, **for approval** |
| Messages, secret, login, window, keyboard, greetd, power, fallback, headless tests | #4 to #9 | Logging in, in a container |
| Security review | #10 | Ready to install, which is #11 |
