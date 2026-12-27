<h1 align="center">
  <img src="docs/media/banner.webp" alt="zgreeter: Wayland login screen for greetd, styled like hyprlock">
</h1>

<p align="center">
  <a href="https://github.com/scottzach1/zgreeter/actions/workflows/checks.yml"><img src="https://github.com/scottzach1/zgreeter/actions/workflows/checks.yml/badge.svg?branch=main" alt="Checks"></a>
  <a href="https://github.com/scottzach1/zgreeter/actions/workflows/tests.yml"><img src="https://github.com/scottzach1/zgreeter/actions/workflows/tests.yml/badge.svg?branch=main" alt="Tests"></a>
  <a href="https://github.com/scottzach1/zgreeter/releases/latest"><img src="https://img.shields.io/github/v/release/scottzach1/zgreeter" alt="Latest release"></a>
  <a href="LICENSE"><img src="https://img.shields.io/github/license/scottzach1/zgreeter" alt="Licence"></a>
</p>

zgreeter is a small Wayland login screen for [greetd](https://git.sr.ht/~kennylevinsen/greetd),
written in Rust. It follows the look of [hyprlock](https://github.com/hyprwm/hyprlock)'s
lock screen — its default sizes, proportions, and blur — showing a blurred wallpaper, a
clock, a round user picture, a name, and a single password box.

It is for people running a Wayland session on Linux who want a minimal, single-session
login screen instead of a full display manager, while keeping `tuigreet` installed as an
automatic fallback if anything goes wrong.

<p align="center">
  <img src="docs/media/login.webp" width="720" alt="robin types a wrong password, the box turns red, then the right one, the box turns green">
</p>

## Features

- **hyprlock-style screen:** blurred wallpaper, clock, round user picture, name, and a
  single password box with Catppuccin Mocha colours by default, rendered on the CPU into
  Wayland shared memory.
- **Straight to the password:** opens ready for the configured user's password. Other PAM
  prompts (such as an expired password or a verification code) and PAM messages appear in
  and below the box.
- **Other users:** press `F4` or click the user name to type another account name. Other
  users get the same configured session and their initial letter in place of the picture.
- **Display mode selection:** optionally asks the compositor for a configured resolution
  and refresh rate via `wlr-output-management`.
- **Restart, shut down, and text login:** `F1`, `F2`, and `F3` (each pressed twice within
  five seconds, or clicked at the bottom and confirmed higher up on the screen).
- **Automatic fallback to tuigreet:** if `cage` or `zgreeter` fails to start, crashes, or
  cannot show a window within ten seconds, `zgreeter-session` cancels any half-finished
  login and starts `tuigreet`.
- **Trial mode:** `dist/zgreeter-trial` lets you test zgreeter on VT 3 from a running
  session without changing your real login.

<p align="center">
  <img src="docs/media/other-user.webp" width="720" alt="F4 is pressed, the name alex is typed, then the password">
</p>

### Status

Version `0.1.0`. It became its author's login screen on 27 December 2026 on one computer
(Arch Linux, NVIDIA RTX 3080, one 5120×1440 monitor), so it has had very little daily use;
the first work week of daily use is still open in
[issue #11](https://github.com/scottzach1/zgreeter/issues/11). Beyond that, it is tested
automatically against the real `greetd`, PAM, `cage`, and `tuigreet` in containers, and by
hand in a virtual machine.

Only Arch Linux has been tested, with `greetd` 0.10.3 and `cage` 0.3.1. Known limits and
what is out of scope are in [docs/scope.md](docs/scope.md). Because `greetd` runs it as the
unprivileged `greeter` user before anyone has logged in and passes your password through it,
read [docs/security.md](docs/security.md) to see what zgreeter does with the password and
what it does not defend against.

## Requirements

Only Arch Linux is tested. Packages needed there:

- **To build:** `git`, `base-devel`, `rust` (`rustup` with current stable Rust also works),
  `libxkbcommon`.
- **To run:** `greetd`, `cage`, `greetd-tuigreet`, `polkit` (required by `logind` for
  restarting, shutting down, and switching VTs).
- **For the default fonts:** `ttf-dejavu`, `ttf-firacode-nerd`.

```sh
sudo pacman -S --needed git base-devel rust libxkbcommon greetd cage greetd-tuigreet polkit ttf-dejavu ttf-firacode-nerd
```

On other distributions, package names, paths, and the greeter user name can differ. The
scripts in `dist/` expect `/usr/bin/cage`, `/usr/bin/tuigreet`, `/usr/bin/systemd-cat`, and
a user named `greeter` (and `zgreeter` itself calls `/usr/bin/systemctl`).

Keep `tuigreet` installed, because it takes over if zgreeter fails.

## Install

Everything zgreeter uses — the program, wrapper script, config, wallpaper, picture, and
fonts — must belong to `root` and be writable only by `root`, and must never live in a home
directory. Otherwise any program running as your normal user could swap it for one that
steals the password.

Clone, build, and install:

```sh
git clone https://github.com/scottzach1/zgreeter
cd zgreeter
cargo build --release --locked
sudo install -m 755 -t /usr/local/bin target/release/zgreeter dist/zgreeter-session
sudo install -m 644 -t /etc/greetd dist/zgreeter.toml dist/zgreeter-trial.toml
```

Optionally, install a PNG user picture as `/etc/greetd/zgreeter.png` with
`sudo install -m 644 /path/to/picture.png /etc/greetd/zgreeter.png`.

### Configure

`dist/zgreeter.toml` holds the author's own values and **must** be changed in
`/etc/greetd/zgreeter.toml`:

- `user`: your login user name.
- `session`: the command that starts your session, for example `"sway"`.
- `environment`: environment variables passed to the session, for example
  `["XDG_SESSION_TYPE=wayland"]`.
- `mode`: display resolution and refresh rate; delete this line to keep the screen's own
  choice.
- `wallpaper` and `picture`: PNG files that the `greeter` user can read, so not inside a
  home directory. A missing wallpaper, picture, or font is logged and ignored rather than
  stopping login.

See [docs/scope.md](docs/scope.md#config) for all settings and defaults.

`/usr/local/bin/zgreeter-session` also holds a second copy of the session command for the
fallback `tuigreet` — edit the line `session='river -no-xwayland'` to match your session.

### Try it first

Try zgreeter without changing your real login. Save your work first, as the screen may go
black:

```sh
sudo dist/zgreeter-trial
```

Run this from a running session. It shows up on VT 3, and your session comes back by itself
after the right password or after two minutes, even if the screen stays black. One wrong
password should turn the box red. Do not try three wrong passwords, because PAM then locks
the account for ten minutes, including for `sudo` and the lock screen. `F1` and `F2` do
nothing in a trial.

### Use it

First, keep a copy of your existing `greetd` config:

```sh
sudo cp /etc/greetd/config.toml /etc/greetd/config.toml.before-zgreeter
```

Then set `[default_session]` in `/etc/greetd/config.toml`:

```toml
[default_session]
command = "/usr/local/bin/zgreeter-session"
user = "greeter"
```

If you currently use another display manager (such as GDM, SDDM, or ly), disable it first
with `sudo systemctl disable NAME` (replacing `NAME` with its service name). Then enable
`greetd` (it is disabled by default on a fresh Arch install):

```sh
sudo systemctl enable greetd
```

Before restarting, make sure you can log in on another VT with `Ctrl+Alt+F2`, or over SSH.
The change takes effect from the next restart; logging out is not enough because `greetd`
reads its config only once.

### If something goes wrong

- Check the log with `journalctl -t zgreeter`.
- Press `F3` twice within five seconds to switch to `tuigreet`; this works even on a black
  screen.
- Press `Ctrl+Alt+F2` for a text login on another VT.
- If no key does anything, press the power button once, which shuts down properly (or log in
  over SSH).

To go back, restore the old config and restart:

```sh
sudo cp /etc/greetd/config.toml.before-zgreeter /etc/greetd/config.toml
```

### Update

From the repository directory, pull, rebuild, and reinstall the two programs in
`/usr/local/bin`:

```sh
git pull
cargo build --release --locked
sudo install -m 755 -t /usr/local/bin target/release/zgreeter dist/zgreeter-session
```

This overwrites `/usr/local/bin/zgreeter-session`, so change its `session='river -no-xwayland'`
line again. Do **not** copy `dist/zgreeter.toml` again, or it will overwrite your settings.
The update takes effect on the next login screen.

### Uninstall

Put the old `greetd` config back **first** — without that, there is no login screen after a
restart. Then delete the installed files:

```sh
sudo mv /etc/greetd/config.toml.before-zgreeter /etc/greetd/config.toml
sudo rm -f /usr/local/bin/zgreeter /usr/local/bin/zgreeter-session /etc/greetd/zgreeter.toml /etc/greetd/zgreeter-trial.toml /etc/greetd/zgreeter.png
```

If you switched from another display manager, also disable `greetd`
(`sudo systemctl disable greetd`) and re-enable your previous one
(`sudo systemctl enable NAME`) before restarting. If you had no display manager before, you
can just run `sudo systemctl disable greetd` to return to a text login. Then restart.

## Using it

### Keys and mouse

| Action | Key or click |
|---|---|
| Submit password or user name | `Enter` (ignored if the password box is empty) |
| Clear the box | `Escape`, `Ctrl+U`, or `Ctrl+Backspace` |
| Restart | `F1` twice within five seconds |
| Shut down | `F2` twice within five seconds |
| Switch to text login (`tuigreet`) | `F3` twice within five seconds |
| Log in as another user | `F4`, or click the user name |

The labels along the bottom (`F1  Restart`, `F2  Shut down`, `F3  Text login`,
`F4  Other user`) can also be clicked. For `F1`–`F3`, the confirmation prompt appears higher
up on the screen, so a double-click in place does not trigger them. When entering another
user's name, pressing `Escape` twice (or waiting 30 seconds without typing) returns to the
configured default user.

### Settings

All configuration lives in `/etc/greetd/zgreeter.toml`: user, session command, environment
variables, display mode, wallpaper, picture, fonts, and colours. See
[docs/scope.md](docs/scope.md#config) for the full list and defaults.

### Documentation

| Document | Covers |
|---|---|
| [docs/scope.md](docs/scope.md) | Features, configuration reference, out-of-scope items, known limits |
| [docs/architecture.md](docs/architecture.md) | Process model, compositor choice, login flow, failure handling, drawing, testing |
| [docs/code-layout.md](docs/code-layout.md) | Crate layout, module map, core types, error handling |
| [docs/security.md](docs/security.md) | Threat model, password handling, what is not defended against, static checks |
| [CONTRIBUTING.md](CONTRIBUTING.md) | Reporting bugs, building, running checks, pull requests, commit format |
| [SECURITY.md](SECURITY.md) | How to report a security vulnerability privately |

### Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) for bug reports, local checks, and pull requests.
For security vulnerabilities, see [SECURITY.md](SECURITY.md) rather than opening a public
issue.

### Licence

BSD-2-Clause. See [LICENSE](LICENSE).
