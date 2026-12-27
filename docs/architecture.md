# Architecture

## Shape

```
 greetd (root) --starts as user greeter--> zgreeter-session (a few lines of sh)
   ^                                          |
   |                                          +-> cage -> zgreeter -> zgreeter-core: what happens next
   |                                          |             |
   +------------- socket: answers ------------|-------------+
                                              +-> tuigreet, if that failed
```

`greetd` runs PAM and starts the session as root. `zgreeter` runs without privileges as the
`greeter` user, and can only answer what PAM asks. `greetd` starts nothing until PAM is
satisfied, whatever the greeter says.

## Crates

| Crate | Directory | Contains | Must not contain |
|---|---|---|---|
| `zgreeter-core` | `crates/core` | Config, greetd's messages, the states of a login, the secret, view, layout | Wayland, sockets, files, processes, the clock, environment variables |
| `zgreeter` | `crates/zgreeter` | Everything below, in one program | Decisions that could be tested in `zgreeter-core` |

| Module of `zgreeter` | Does |
|---|---|
| `main` | CLI arguments (`--trial`, `--cancel`), memory protection, and the main event loop |
| `draw` | Pictures, blur, text and rounded boxes, into memory |
| `scene` | Puts the login screen together from those |
| `window` | The fullscreen window and its shared-memory buffers |
| `display` | Draws the scene again when something has changed, and maps clicks to keys |
| `keyboard` | Key presses to letters via `xkbcommon`, with key repeat |
| `mouse` | Pointer position, clicks, and cursor arrow |
| `mode` | Asks the compositor for the configured screen mode |
| `greeter` | Passes events to `Login` in `zgreeter-core`, and carries out its effects |
| `greetd` | The Unix socket to `greetd` |
| `programs` | The only place that starts programs, which is `/usr/bin/systemctl` |

## Rules

1. **`zgreeter-core` decides.** Keys, answers from `greetd`, and timestamps go in, and
   effects come out. Every order of events can be tested without a compositor or `greetd`.
2. **Never block the main loop.** It polls Wayland, `greetd`, and deadlines. PAM takes
   around two seconds to refuse a password, and the clock keeps updating meanwhile.
3. **One type holds the password.** It has a fixed place in memory, cannot be copied or
   printed, and is overwritten when cleared or dropped. See [security](security.md).
4. **Looks never stop a login.** Without a wallpaper, picture, or font it still works.

## Compositor

| Option | Needs | Trade-offs |
|---|---|---|
| **cage 0.3.1** | One ~67 KB package (on Arch); depends on `wlroots` 0.20, `wayland`, and `libxkbcommon`, which are already installed only if another compositor uses the same `wlroots` | Shows one program fullscreen. Lets it set the mode via `wlr-output-management`. `-s` keeps VT switching working. Returns the program's exit code |
| river 0.5.2 | Already installed if the user runs river | Needs a window-management client and an `init` script, so zgreeter would have to act as both. Brings hotkeys, layers, and other features a login screen does not need |
| None, with DRM directly | `libinput`, `libseat`, and `unsafe` code | Replaces a tested compositor with an untested custom one |

`cage` is the smallest option. It does nothing else, and returning its client's exit code
is what the fallback script needs. `zgreeter` only uses standard Wayland protocols
(`wl_compositor`, `xdg-shell`, `wl_shm`, `wl_seat`, and optionally `wlr-output-management`
for `mode`), so another compositor that supports them would work too.

## Login

| Event or greetd response | zgreeter |
|---|---|
| Starting | Sends `cancel_session`, in case a greeter before it crashed, and then `create_session` with the configured user |
| `auth_message` `secret` or `visible` | Waits for an answer in the box. `"Password"` / `"Password:"` shows `"Password..."` as on hyprlock; anything else is shown as PAM wrote it (up to 40 characters) |
| `auth_message` `info` or `error` | Shows it below the box (up to 3 wrapped lines) and confirms it at once without a response (`post_auth_message_response` with no `response` field) |
| `error` `auth_error` (after answering) | Turns the box red, sends `cancel_session`, and starts a new session |
| `error` `error` (after answering) | Same, and displays its description below the box |
| `success` after the questions | Sends `start_session` (or, in `--trial` mode, sends `cancel_session`, shows `"The login works"` for three seconds, and exits with 0) |
| `success` after `start_session` | Exits with 0. `greetd` starts the session once the greeter exits |
| `error` before anything was asked, such as for a locked account | Cancels and waits for `Enter` (`"Press Enter to try again"`). Trying again immediately could loop forever |
| Closes the socket | Exits with an error. `greetd` is gone, and systemd starts it again |

Cancelling after a failure is required because `greetd` keeps a failed login open and
refuses the next one until it is cancelled.

What is typed while PAM is checking is ignored.

`greetd` joins the session command array with spaces and passes it to `/bin/sh`, after
loading `/etc/profile` and `~/.profile`. So `session` is a single string and works as in a
shell.

## When something fails

`zgreeter-session` runs `cage`. If that exits with anything other than 0, it runs
`zgreeter --cancel` and then starts `tuigreet`.

| Failure | What happens |
|---|---|
| `cage` or `zgreeter` cannot start, or the config is empty or has a mistake | `tuigreet` |
| `zgreeter` crashes, including during a login | `tuigreet`, after the half-finished login is cancelled |
| Configured display mode takes more than three seconds or is refused | `zgreeter` logs a message and keeps the screen's current mode |
| No window appears within ten seconds | `zgreeter` exits with an error, so `tuigreet` |
| `zgreeter` hangs, or the screen stays black | `Ctrl+Alt+F2` gives a text login, as `cage -s` allows VT switching |
| `zgreeter` works, but cannot log you in (such as a wrong user in the config) | `F3` twice ends it with an error, so `tuigreet`. This also works on a black screen |
| `cage` hangs | Nothing detects it, and `cage` is also what switches VTs. Use SSH or press the power button once |
| `cage` crashes after a login that succeeded | `tuigreet` appears for up to five seconds, then `greetd` ends it and starts the session |
| `tuigreet` fails as well | `greetd` exits, and systemd restarts it up to five times in 30 seconds, then `Ctrl+Alt+F2`. If each failure takes longer than that, it keeps retrying and switching back to VT 1 |

**The half-finished login.** If a greeter dies, `greetd` 0.10.3 does not cancel the login it
had begun, and would tell `tuigreet` that a session is already being configured.
`zgreeter-session` therefore runs `zgreeter --cancel` before starting `tuigreet`.

`dev/headless.sh` tests crashes of `zgreeter` and `cage`, a bad config, a missing `cage`,
and `F3`. A hanging `cage` was tested in a virtual machine. The other failure rows are not
automated.

## Drawing

Everything is drawn on the CPU into Wayland shared memory. The blurred background is
rendered once for each screen size. After that, only the middle area and the bottom line
are redrawn when something changes, so there is no per-frame rendering loop to maintain at
high refresh rates.

The shared-memory buffer is written through its file descriptor (`write_all_at`) rather
than memory-mapped, which would require `unsafe`.

**Matching hyprlock 0.9.8.** The sizes and positions are those of the author's `hyprlock.conf`,
and how they turn into pixels follows hyprlock's source code. Only contrast and brightness are
hyprlock's defaults. The picture, and the clock above it, are zgreeter's own:

| Part | How |
|---|---|
| Font sizes | Points at 96 dpi, so 64 pt is 85.3 pixels |
| Box | 320×50 inside a 2-pixel outline, fully rounded. Dots are 12 pixels wide (a quarter of the box height, rounded to an even number) and 2 pixels apart (a fifth of a dot's width, rounded down) |
| Text in the box | 12 points (a quarter of the box height, rounded down) |
| Background | hyprlock's default contrast of 0.8917 and brightness of 0.8172, which darken the image |
| Blur | hyprlock's blur (size 6, 2 passes) spreads light like a Gaussian blur with a standard deviation of 12.2 pixels. Three box blurs at a quarter of the resolution match that |

hyprlock's slight noise and saturation boost are omitted. Compared to a capture of real
hyprlock scaled to 2000 pixels, the background differs by 0.4% (root mean square).

## Dependencies

| Crate | For |
|---|---|
| `wayland-client`, `wayland-protocols`, `wayland-protocols-wlr` | Fullscreen window and display mode |
| `xkbcommon` | Keycodes to characters, using the same C library that `cage` uses |
| `rustix` | Polling, shared memory (`memfd`), disabling core dumps and tracing |
| `ab_glyph` | Text rendering |
| `png` | Wallpaper and user picture decoding |
| `jiff` | Local time (using system zoneinfo only; no bundled tzdata) |
| `toml`, `serde`, `serde_json` | Config and `greetd` IPC messages |
| `zeroize` | Overwriting sensitive memory so the compiler cannot optimize it away |

`wayland-client` is used directly rather than `smithay-client-toolkit`, because
`smithay-client-toolkit` hands out typed text in ordinary `String`s that remain in memory.

External programs: `/usr/bin/systemctl`, only for restarting and shutting down.

Polkit must be running. Without it, `logind` refuses to restart, shut down, or switch VTs.

## Testing

| Level | What | When |
|---|---|---|
| Unit | `zgreeter-core`: state-machine event sequences, config parsing, damaged messages, secret zeroization. `zgreeter`: drawing and key mapping | Every change |
| Pictures | Renders every UI state to PNGs with `cargo run --release --example picture -- CONFIG FOLDER [WIDTH HEIGHT]` | When the look changes |
| Headless | Real `greetd`, PAM, `cage`, and `tuigreet` in Arch containers (`dev/headless.sh`) with a virtual keyboard and mouse. Also checks that the password is gone from process memory and absent from logs | Every change |
| Fuzz | Config and `greetd` message parsing | Done once with a throwaway fuzzer during the security review in [issue #10](https://github.com/scottzach1/zgreeter/issues/10) (no fuzz targets are kept in the repo) |
| Virtual machine | `systemd`, `logind`, real display modes, VTs, restarting, shutdown, fallbacks. Run by hand | Before a release, and when startup or mode handling changes |
| Real session | Real hardware (the author's NVIDIA RTX 3080 and Samsung Odyssey G9) and VT switching, via `dist/zgreeter-trial` | Before installing changes to startup or mode handling |

## Verified

Checked on 2026-12-27.

| Fact | How |
|---|---|
| `greetd` keeps a login whose greeter died | `client_handler` in the source of `greetd` 0.10.3 returns at the end of the connection without cancelling |
| `greetd` passes the session command to a shell | `worker` in `greetd` 0.10.3 |
| `greetd` exits when the greeter ends without starting a session | `check_children` in `greetd` 0.10.3 |
| `cage` returns the exit code of its client | `cleanup_primary_client` in the source of `cage` 0.3.1. If `cage` is terminated by a signal, it returns 0, which only `greetd` sends when shutting down |
| Drawing takes 0.2 s for the background at 5120×1440, and 4 to 11 ms per redraw after that | `cargo run --release --example picture -- ...` |
| `cage` allows a client to set the display mode | Headless container test, and a virtual machine: switched from 1920×1080 (preferred) to 2560×1080 |
| The mode, text, and picture survive VT switching (`Ctrl+Alt+F2` and `Ctrl+Alt+F1`) | Virtual machine |
| Login starts `river` on VT 1 as the user, and logging out returns to `zgreeter` | Virtual machine |
| `F1` restarts, `F2` shuts down, `F3` switches to `tuigreet`, which logs in | Virtual machine |
| `tuigreet` appears on VT 1 after a crash of `zgreeter` or `cage`, a config error, or missing `cage` | Virtual machine |
| `dist/zgreeter-trial` runs alongside an active session without disturbing it; launching from a terminal needs `systemd-run`, because `logind` grants no seat to a process already in a session | Virtual machine |
| The trial returns to the running session after the right password or on timeout, even when `cage` hangs | Virtual machine, with `cage` stopped via signal |
| `cage` runs on an NVIDIA RTX 3080 and lists 5120×1440 at 120 Hz for a Samsung Odyssey G9 | `cage` log on real hardware, where logging in after reboot succeeds |
| Mouse clicks work on all bottom labels and on the user name | Headless container test and virtual machine |
| The power button shuts down cleanly when `cage` hangs | Virtual machine, within five seconds |
| The password is gone from memory once sent | Headless container test finds it in `/proc/<pid>/mem` while typed, and does not find it while `greetd` is paused with `SIGSTOP` before replying |

## Risks

| Risk | Response |
|---|---|
| `cage` breaks with NVIDIA after an update to either | Automatic fallback to `tuigreet` |
| Switching display modes makes the screen black briefly | Expected on mode changes; nothing is drawn until the mode change settles (or times out after three seconds) |
| hyprlock changes how it draws | Compare again; all layout and colour numbers live in `crates/core/src/layout.rs` and `crates/core/src/config.rs` |
