# Code layout

**Status:** agreed in [#1], and built. [Architecture](architecture.md) says what the parts do and why.
This says where the code goes, and what passes between the parts.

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
  main.rs                 arguments, and the main loop
  greeter.rs              Greeter: runs the login, and carries out its effects
  display.rs              Display: draws again when something has changed
  scene.rs                Scene: the login screen, and what a click hits
  draw.rs                 Canvas: blending, blur, text, rounded boxes
  window.rs               App: the surface, its buffers, and what the compositor says
  keyboard.rs             xkbcommon, repeating
  mouse.rs                clicks, and the arrow
  mode.rs                 the screen mode
  greetd.rs               the socket
  programs.rs             the only place that starts programs

crates/zgreeter/examples/
  picture.rs              every state as a PNG
  click.rs                a virtual mouse, for the tests

dist/                     what is installed: zgreeter-session and the configs. And zgreeter-trial
dev/check.sh              every check, which is also what CI runs
dev/headless.sh           the whole program with the real greetd, in containers
```

## Types that hold it together

```rust
// core::login
enum Event { Key(Key), CapsLock(bool), Response(Response), PowerFailed, Tick }
enum Key { Letter(char), Backspace, Clear, Enter, OtherUser, Power(Power) }
enum Effect {
    Send(Request),
    Finish,                         // the session is scheduled, or a trial is over, so exit
    Power(Power),
}
impl Login {
    fn handle(&mut self, event: Event, now: u64) -> Vec<Effect>;     // milliseconds
    fn deadline(&self) -> Option<u64>;
    fn view(&self) -> View<'_>;
}

// core::view. The length of a secret, but not the secret.
struct View<'a> {
    user: &'a str,
    has_picture: bool,
    state: BoxState,
    content: Content<'a>,
    message: &'a str,
    power: Option<Power>,           // pressed once
}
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

[#1]: https://github.com/scottzach1/zgreeter/issues/1
