# Architecture

**Status:** agreed in [#1], and built.

## Shape

```
 greetd (root) --starts as user greeter--> zgreeter-session (a few lines of sh)
   ^                                          |
   |                                          +-> cage -> zgreeter -> core: what happens next
   |                                          |             |
   +------------- socket: answers ------------|-------------+
                                              +-> tuigreet, if that failed
```

greetd runs PAM and starts the session as root. zgreeter runs without privileges, and can
only answer what PAM asks. greetd starts nothing until PAM is satisfied, whatever the
greeter says.

## Crates

| Crate | Contains | Must not contain |
|---|---|---|
| `core` | Config, greetd's messages, the states of a login, the secret, layout | Wayland, sockets, files, processes, the clock |
| `zgreeter` | Everything below, in one program | Decisions that could be tested in `core` |

| Module of `zgreeter` | Does |
|---|---|
| `draw` | Pictures, blur, text and rounded boxes, into memory |
| `scene` | Puts the login screen together from those |
| `window` | The fullscreen window and its buffers |
| `display` | Draws the scene again when something has changed, and knows what is on the screen for a click |
| `keyboard` | From key presses to letters, with repeat |
| `mouse` | Where it is, its clicks, and its arrow |
| `mode` | Asks the compositor for the configured mode |
| `greeter` | Passes events to the login in `core`, and carries out its effects |
| `greetd` | The socket |
| `programs` | The only place that starts programs, which is `systemctl` |

## Rules

1. **`core` decides.** Keys, answers of greetd and the time go in, and effects come out. So
   every order of events can be tested without a compositor or greetd.
2. **Never block the main loop.** It polls Wayland, greetd and the time. PAM takes two
   seconds to refuse a password, and the clock goes on meanwhile.
3. **One type holds the password.** It has a fixed place in memory, cannot be copied or
   printed, and is overwritten when dropped. See [security](security.md).
4. **Looks never stop a login.** Without a wallpaper, picture or font it still works.

## Compositor

| | Needs | For |
|---|---|---|
| **cage 0.3.1** | One package of 67 KB, whose dependencies are installed | Shows one program fullscreen. Lets it set the mode. `-s` keeps switching VTs working. Returns the exit code of the program |
| river 0.5.2 | Nothing new | Needs a window manager client and an `init` script, so zgreeter would have to be both. Has hotkeys, layers and much else that a login does not need |
| None, with DRM directly | libinput, libseat, and `unsafe` code | Would replace a tested compositor with an untested one of ours |

cage is the smallest. It does nothing else, and its exit code is what the fallback needs.
zgreeter only uses common protocols, so another compositor would do as well.

## Login

| greetd says | zgreeter |
|---|---|
| Starting | Sends `cancel_session`, in case a greeter before it crashed, and then `create_session` with the user |
| `auth_message` `secret` or `visible` | Waits for an answer in the box. "Password:" shows as on the lock screen, anything else as PAM wrote it |
| `auth_message` `info` or `error` | Shows it below the box and confirms it at once |
| `error` `auth_error` | Turns the box red, sends `cancel_session`, and starts again |
| `error` `error` | The same, with its description |
| `success` after the questions | Sends `start_session` |
| `success` after that | Exits with 0. greetd starts the session once the greeter is gone |
| `error` before anything was asked, such as for a locked account | Cancels, and waits for Enter. Trying at once could go on forever |
| Closes the socket | Exits with an error. greetd is gone, and systemd starts it again |

Cancelling is needed because greetd keeps a login that failed and refuses the next one.

What is typed while PAM is checking is ignored.

greetd joins the session command with spaces and gives it to `/bin/sh`, after loading
`/etc/profile` and `~/.profile`. So `session` is one string and works as in a shell.

## When something fails

`zgreeter-session` runs cage. If that ends with anything but 0, it starts tuigreet.

| Failure | What happens |
|---|---|
| cage or zgreeter cannot start | tuigreet |
| zgreeter crashes, also during a login | tuigreet, after the half-finished login is cancelled |
| No window appears within ten seconds | zgreeter exits with an error, so tuigreet |
| zgreeter hangs, or the screen stays black | Ctrl+Alt+F2 gives a text login, as `cage -s` allows it |
| zgreeter works, but not as it should, such as with the wrong user in the config | F3 twice ends it, so tuigreet. That also works if the screen is black |
| cage hangs | Nothing notices it, and it is also what switches VTs. ssh, or the power button |
| cage crashes after a login that worked | tuigreet shows up for up to five seconds. Then greetd ends it and starts the session |
| tuigreet fails as well | greetd exits, and systemd starts it again, up to five times in 30 seconds. Then Ctrl+Alt+F2. If each failure takes longer than that, it goes on, and comes back to VT 1 each time |

**The half-finished login.** If a greeter dies, greetd 0.10.3 does not cancel the login that
it had begun, and would tell tuigreet that one is already being configured.
`zgreeter-session` therefore runs `zgreeter --cancel` first.

`dev/headless.sh` tests crashes of both, a config with a mistake, a missing cage, and F3. A
cage that hangs was tested in a virtual machine. The others are not tested.

## Drawing

Everything is drawn on the CPU into shared memory. The background is made once for each size.
After that only the middle and the bottom line are drawn again, when something changes, so
there are no frames to keep up with at 120 Hz.

The buffer is written through its file descriptor and not mapped, which would need
`unsafe`.

**Like hyprlock 0.9.8.** Sizes follow its source, not measurements:

| Part | How |
|---|---|
| Font sizes | Points at 96 dpi, so 64 is 85.3 pixels |
| Box | 320×50 inside a 2 pixel outline, fully rounded. Dots a quarter of its height, and a fifth of their own width apart |
| Text in the box | A quarter of its height, in points |
| Background | Its default contrast of 0.8917 and brightness of 0.8172, which make it darker than the picture |
| Blur | hyprlock's, with size 6 in 2 passes, spreads light like a Gaussian blur with a standard deviation of 12 pixels. Three box blurs on a quarter of the size do the same |

Its slight noise and its boost of saturation are left out. Next to a capture of the real lock
screen, scaled to 2000 pixels, the background differs by 0.4 % (root mean square).

## Dependencies

| Crate | For |
|---|---|
| `wayland-client`, `wayland-protocols`, `wayland-protocols-wlr` | The window, and the mode |
| `xkbcommon` | From keys to letters, through the C library that cage uses too |
| `rustix` | Polling, shared memory, no core dumps |
| `ab_glyph` | Text |
| `png` | Pictures |
| `jiff` | The local time |
| `toml`, `serde`, `serde_json` | Config and greetd's messages |
| `zeroize` | Clearing memory in a way that the compiler does not remove |

No smithay-client-toolkit, unlike in znip: it hands out typed text in ordinary strings,
which stay in memory. Programs: `systemctl`, only for restarting and shutting down.

Polkit has to run. Without it, logind refuses to restart, to shut down and to switch VTs.

## Testing

| Level | What | When |
|---|---|---|
| Unit | `core`: every order of events, config, damaged messages, clearing the secret. In `zgreeter`: drawing, and what keys mean | Every change |
| Pictures | Every state drawn to a PNG with `cargo run --release --example picture` | When the look changes |
| Headless | The real greetd, PAM, cage and tuigreet in a container, with a virtual keyboard and mouse. Also looks for the password in memory and in the log | Every change |
| Fuzz | Config, greetd's messages | Once, in the review before daily use |
| Virtual machine | systemd, logind, real modes, VTs, restarting. By hand, as a boot takes a minute | Before a release, and when the start or the mode changes |
| Real session | The G9, NVIDIA, switching VTs. With `dist/zgreeter-trial` | Before installing a change to the start or the mode |

## Verified

Checked on 2026-12-27.

| Fact | How |
|---|---|
| greetd keeps a login whose greeter died | `client_handler` in the source of greetd 0.10.3 returns at the end of the connection without cancelling |
| It gives the command to a shell | `worker` in the same |
| It exits when the greeter ends without a session | `check_children` in the same |
| cage returns the exit code of its program | `cleanup_primary_client` in the source of cage 0.3.1. If cage is told to end by a signal, it returns 0, but only greetd does that, when it ends itself |
| Drawing takes 0.2 s for the background at 5120×1440, and 4 to 11 ms after that | `cargo run --release --example picture` |
| cage allows a program to set the mode | The headless test, and a virtual machine: from 1920×1080, which its screen prefers, to 2560×1080 from its list |
| The mode, the letters and the picture come back after Ctrl+Alt+F2 and Ctrl+Alt+F1 | Virtual machine |
| A login starts river on VT 1 as the user, and logging out leads back to zgreeter | Virtual machine |
| F1 restarts, F2 shuts down, F3 leads to tuigreet, which logs in | Virtual machine |
| tuigreet appears on VT 1 after a crash of zgreeter or cage, a mistake in the config, and without cage | Virtual machine |
| The trial runs next to a session, which stays as it is. From a terminal it needs `systemd-run`, as logind gives no seat to a process that is in a session already | Virtual machine |
| The trial leads back to the session after the right password or by itself, also when cage hangs | Virtual machine, with cage stopped by a signal |
| cage runs with the RTX 3080, and lists 5120×1440 at 120 Hz for the G9 | Its log on the real computer, where logging in after a restart works |
| The mouse can click everything at the bottom, and the name | The headless test, and a virtual machine |
| The power button shuts down when cage hangs | The same, within five seconds |
| The password is gone from memory once it is sent | The headless test finds it while it is typed, and not while greetd is stopped before the answer |

## Risks

| Risk | Response |
|---|---|
| cage has trouble with NVIDIA, after an update of either | tuigreet |
| The mode change makes the screen black for a moment | Expected, as with `monitor.sh`. Nothing is drawn before it is done |
| hyprlock changes its look | Compare again. The numbers are in one file |

[#1]: https://github.com/scottzach1/zgreeter/issues/1
