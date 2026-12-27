# Code layout

[Architecture](architecture.md) explains what the parts do and why. This describes where
the code lives and what passes between the parts.

## Files

```
crates/core/src/          zgreeter-core: no Wayland, sockets, files, processes, clock or env
  config.rs               Config, and parsing it from TOML
  message.rs              Request and Response, as greetd-ipc(7) defines them
  secret.rs               Secret: the password buffer
  login.rs                Login: state machine from events to effects
  view.rs                 View: everything the drawing code is allowed to see
  layout.rs               positions, sizes, message wrapping, and hyprlock's numbers

crates/zgreeter/src/      zgreeter: the binary
  main.rs                 CLI arguments, memory protection, and the main loop
  greeter.rs              Greeter: drives Login and carries out its effects
  display.rs              Display: redraws when something has changed
  scene.rs                Scene: composes the login screen and maps clicks to keys
  draw.rs                 Canvas: blending, blur, text, rounded boxes, PNG decoding
  window.rs               App: the Wayland surface, shared-memory buffers, and events
  keyboard.rs             xkbcommon key mapping and key repeat
  mouse.rs                pointer tracking, clicks, and cursor arrow
  mode.rs                 display mode selection via wlr-output-management
  greetd.rs               the Unix socket to greetd
  programs.rs             the only module that starts external programs (/usr/bin/systemctl)

crates/zgreeter/examples/
  picture.rs              renders every UI state as a PNG without a compositor
  click.rs                virtual pointer click helper for the headless tests

dist/                     installed files: zgreeter-session, configs, and zgreeter-trial
dist/arch/PKGBUILD        the Arch package, which .github/workflows/package.yml adds to each release
dev/check.sh              runs all CI checks locally
dev/headless.sh           end-to-end tests with real greetd, PAM, cage, and tuigreet in containers
dev/tools.sh              downloads and verifies pinned check tools
dev/rules/                ast-grep rules enforcing architectural boundaries
dev/hooks/                git pre-commit (gitleaks) and commit-msg hooks
dev/demo/                 record.sh and record-inside.sh record the README animations in a container; banner.sh and banner.html render the banner
docs/release-notes/      the text of each release
docs/media/               banner and recorded login animations for the README
```

## Types that hold it together

```rust
// zgreeter_core::login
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

// zgreeter_core::view — carries the length of a secret, never the secret itself.
struct View<'a> {
    user: &'a str,
    has_picture: bool,
    state: BoxState,
    content: Content<'a>,
    message: &'a str,
    power: Option<Power>,           // pressed once, awaiting confirmation
}
enum BoxState { Ready, Checking, Failed }
enum Content<'a> { Prompt(&'a str), Dots(usize), Text(&'a str) }
enum Power { Restart, ShutDown, TextLogin }

// zgreeter_core::secret — intentionally no Debug, Clone, or Display.
struct Secret { bytes: Box<[u8; 1024]>, length: usize }
```

`Request::frame` writes the greetd IPC payload into a `Zeroizing<Vec<u8>>` pre-allocated
large enough to avoid reallocation during JSON escaping, so the encoded message leaves no
password copy behind in memory either.

## Errors

Functions return `Result<_, String>` with a message for the log. Any error that reaches
`main` is printed to stderr and exits the process with status 1, causing `zgreeter-session`
to cancel any open login and fall back to `tuigreet`.
