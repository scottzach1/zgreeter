<h1 align="center">
  <img src="docs/media/banner.webp" alt="zgreeter: Wayland login screen for greetd, styled like hyprlock">
</h1>

<p align="center">
  <a href="https://github.com/scottzach1/zgreeter/actions/workflows/checks.yml"><img src="https://github.com/scottzach1/zgreeter/actions/workflows/checks.yml/badge.svg?branch=main" alt="Checks"></a>
  <a href="https://github.com/scottzach1/zgreeter/actions/workflows/tests.yml"><img src="https://github.com/scottzach1/zgreeter/actions/workflows/tests.yml/badge.svg?branch=main" alt="Tests"></a>
  <a href="https://github.com/scottzach1/zgreeter/releases"><img src="https://img.shields.io/github/v/release/scottzach1/zgreeter" alt="Latest version"></a>
  <a href="LICENSE"><img src="https://img.shields.io/github/license/scottzach1/zgreeter" alt="Licence"></a>
  <a href="rust-toolchain.toml"><img src="https://img.shields.io/badge/rust-stable-orange" alt="Rust, stable"></a>
</p>

zgreeter is a small Wayland login screen for [greetd](https://git.sr.ht/~kennylevinsen/greetd),
written in Rust. It is drawn the way [hyprlock](https://github.com/hyprwm/hyprlock) draws a
lock screen: a blurred wallpaper, a clock, a round picture, a name, and one password box.

It is for people on Linux with one main user and one Wayland session, who want a minimal
login screen instead of a full display manager. `tuigreet` stays installed and takes over
if anything goes wrong.

<p align="center">
  <img src="docs/media/login.webp" width="720" alt="robin types a wrong password. The box is green while it is checked, and then red. The right password turns it green again.">
</p>

## What it does

- **Looks like hyprlock:** blurred wallpaper, clock, round user picture, name, and a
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
- **Trial mode:** `zgreeter-trial` lets you test zgreeter on VT 3 from a running
  session without changing your real login.

<p align="center">
  <img src="docs/media/other-user.webp" width="720" alt="F4 is pressed, the name alex is typed, then the password">
</p>

## Status and known limits

Version `0.1.0`, and new. It has been its author's login screen since 27 December 2026, on
one computer (Arch Linux, NVIDIA RTX 3080, one 5120×1440 monitor), so it has had very little
daily use. The first work week is still open in
[issue #11](https://github.com/scottzach1/zgreeter/issues/11). Beyond that, it is tested
automatically against the real `greetd`, PAM, `cage` and `tuigreet` in containers, and by
hand in a virtual machine.

- Only Arch Linux has been tested, with `greetd` 0.10.3 and `cage` 0.3.1.
- The package is only for Arch on x86_64, and you [update it yourself](#updating).
- The keyboard layout is US unless you [set another one](#configure). Dead keys and Compose
  do not work. Num Lock starts off, so press it before you use the keypad.
- Several monitors have not been tested.
- Pictures have to be PNG files.

[docs/scope.md](docs/scope.md) has the rest. zgreeter runs before anyone has logged in, as
the unprivileged user `greeter`, and passes your password to `greetd`. Read
[docs/security.md](docs/security.md) for what it does with the password, and what it does
not defend against.

## Requirements

- **Arch Linux on x86_64.** Nothing else is tested. On other distributions you have to
  [build it by hand](CONTRIBUTING.md#installing-by-hand).
- **A graphics driver that can run a Wayland compositor.**

The package installs the rest, such as `greetd`, `cage`, the default fonts, and `tuigreet`,
which takes over if zgreeter fails.

## Installing

```sh
curl -fLO https://github.com/scottzach1/zgreeter/releases/latest/download/zgreeter-x86_64.pkg.tar.zst
sudo pacman -U zgreeter-x86_64.pkg.tar.zst
```

This does not change your login yet. You configure zgreeter, try it, and then switch to it,
as described below.

To build the same package yourself, clone the repository and run `makepkg -si` in `dist/arch`.

Optionally, install a PNG user picture as `/etc/greetd/zgreeter.png` with
`sudo install -m 644 /path/to/picture.png /etc/greetd/zgreeter.png`. Pictures and fonts for
zgreeter must be writable only by `root`, like everything else it uses.

If you installed an earlier copy by hand, go on with
[Moving from a build by hand](#moving-from-a-build-by-hand). Otherwise, go on here.

### Configure

Fill in `user` and `session` in `/etc/greetd/zgreeter.toml`. While they are empty, `tuigreet`
shows up instead of zgreeter. The rest is optional:

- `user`: your login user name.
- `session`: the command that starts your session, for example `"sway"`.
- `environment`: environment variables passed to the session, for example
  `["XDG_SESSION_TYPE=wayland"]`.
- `mode`: display resolution and refresh rate. Without it, the screen chooses.
- `wallpaper` and `picture`: PNG files that the `greeter` user can read, so not inside a
  home directory. If one is missing, the login still works: without a wallpaper the
  background is a plain dark colour.

See [docs/scope.md](docs/scope.md#config) for all settings and defaults.

The fallback `tuigreet` starts the same `session`, if that line is as simple as in the
example. Otherwise it offers the sessions that are installed. It does not use `environment`,
only `XDG_SESSION_TYPE=wayland`.

**If your keyboard is not US,** set its layout before you try zgreeter. Otherwise the right
password can count as a wrong one. Add a line such as this to `/etc/environment`, which also
applies to the sessions of all users:

```
XKB_DEFAULT_LAYOUT=de
```

On the login screen, `F4` shows what you type, so you can check the layout there without
typing your password.

### Try it first

This shows zgreeter without changing your real login. Save your work first, as the screen
may go black. Run it from your session, with VT 3 free:

```sh
sudo zgreeter-trial
```

It shows up on VT 3. Your session comes back by itself after the right password, or after
two minutes, even if the screen stays black. One wrong password should turn the box red. Do
not try three, because PAM then locks the account for ten minutes, also for `sudo` and the
lock screen. `F1` and `F2` do not restart or shut down in a trial.

Do not run it over SSH while nobody is logged in: it also restarts a login screen that is
waiting on VT 1.

**The trial does not start your session,** so it does not notice a wrong `session`. Check
the command before you go on. If it is wrong, each login leads straight back to the login
screen. The way out is to choose another session in `tuigreet`, or a text login with
`Ctrl+Alt+F2`.

### Use it

First, keep a copy of your `greetd` config. `-n` keeps an older copy if there is one:

```sh
sudo cp -n /etc/greetd/config.toml /etc/greetd/config.toml.before-zgreeter
```

Then set `[default_session]` in `/etc/greetd/config.toml`:

```toml
[default_session]
command = "/usr/bin/zgreeter-session"
user = "greeter"
```

If you have another display manager, such as GDM, SDDM or ly, disable it with
`sudo systemctl disable NAME`. `systemctl status display-manager` shows its name. Changing
from another display manager has not been tested.

Then enable `greetd`, which is disabled on a fresh Arch install. Until you do, there is only a
text login after a restart if you have disabled another display manager:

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

To go back, restore the old config:

```sh
sudo cp /etc/greetd/config.toml.before-zgreeter /etc/greetd/config.toml
```

If you had another display manager, run `sudo systemctl disable greetd` and
`sudo systemctl enable NAME` instead. Then restart.

### Updating

Download the newest package and install it with the two commands from
[Installing](#installing). `pacman -Syu` does not do it. Your settings stay: if the example
config has changed, pacman puts the new one next to yours as `zgreeter.toml.pacnew`. The
update takes effect on the next login screen.

zgreeter is not on the AUR. An AUR helper such as `paru` or `yay` looks there by name, so it
could offer you somebody else's package as an update if that name ever appears. To rule that
out, add this under `[options]` in `/etc/pacman.conf`. `pacman -U` still updates zgreeter.

```
IgnorePkg = zgreeter
```

### Moving from a build by hand

Copies in `/usr/local/bin` keep running until you switch, so do this in order. If you delete
them first, there is no login screen after a restart.

1. Install the package. pacman keeps your `/etc/greetd/zgreeter.toml`, and puts the example
   next to it as `zgreeter.toml.pacnew`, which you can delete.
2. If pacman said that it installed a `zgreeter-trial.toml.pacnew`, use that one, as the old
   one starts the old copy:

   ```sh
   sudo mv /etc/greetd/zgreeter-trial.toml.pacnew /etc/greetd/zgreeter-trial.toml
   ```
3. In `/etc/greetd/config.toml`, change `/usr/local/bin/zgreeter-session` to
   `/usr/bin/zgreeter-session`.
4. Check that `Ctrl+Alt+F2` gives you a text login, in case there is a typo in the path. Then
   restart, and log in.
5. Delete the old copies:

   ```sh
   sudo rm /usr/local/bin/zgreeter /usr/local/bin/zgreeter-session
   ```

### Uninstalling

Put the old `greetd` config back **first** — without that, there is no login screen after a
restart. Then remove the package:

```sh
sudo mv /etc/greetd/config.toml.before-zgreeter /etc/greetd/config.toml && sudo pacman -R zgreeter
```

Do not use `pacman -Rs` if you still log in with `greetd` or `tuigreet`, as it can remove
them too. pacman keeps settings that you changed as `/etc/greetd/zgreeter.toml.pacsave`. You
can delete that file, and your `zgreeter.png`.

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
up on the screen, so a double-click in place does not trigger them.

While you type another user's name, `Escape` clears it. When it is empty, `Escape`, `F4` or
`Enter` lead back to the usual user, and so do 30 seconds without a key.

### Settings

All configuration lives in `/etc/greetd/zgreeter.toml`: user, session command, environment
variables, display mode, wallpaper, picture, fonts, and colours. See
[docs/scope.md](docs/scope.md#config) for the full list and defaults.

## Documentation

| Document | Covers |
|---|---|
| [docs/scope.md](docs/scope.md) | Features, configuration reference, out-of-scope items, known limits |
| [docs/architecture.md](docs/architecture.md) | Process model, compositor choice, login flow, failure handling, drawing, testing |
| [docs/code-layout.md](docs/code-layout.md) | Crate layout, module map, core types, error handling |
| [docs/security.md](docs/security.md) | Threat model, password handling, what is not defended against, static checks |
| [CONTRIBUTING.md](CONTRIBUTING.md) | Reporting bugs, building, running checks, pull requests, commit format |
| [SECURITY.md](SECURITY.md) | How to report a security vulnerability privately |

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) for bug reports, local checks, and pull requests.
For security vulnerabilities, see [SECURITY.md](SECURITY.md) rather than opening a public
issue.

## Licence

BSD-2-Clause. See [LICENSE](LICENSE).
