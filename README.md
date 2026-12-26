# zgreeter

A login screen for [greetd](https://git.sr.ht/~kennylevinsen/greetd) on Wayland that
looks like my lock screen: a blurred wallpaper, a clock, a picture, and one password box.

## Status

It works on my computer in a trial, and is not my real login screen yet.
See [docs/scope.md](docs/scope.md), [docs/architecture.md](docs/architecture.md),
[docs/code-layout.md](docs/code-layout.md) and [docs/security.md](docs/security.md).

## Install

Everything has to belong to root. Otherwise any program could replace the login screen with
one that steals the password. Keep tuigreet installed, as it takes over when zgreeter fails.

```sh
sudo pacman -S --needed cage greetd-tuigreet
cargo build --release --locked
sudo install -m 755 -t /usr/local/bin target/release/zgreeter dist/zgreeter-session
sudo install -m 644 -t /etc/greetd dist/zgreeter.toml dist/zgreeter-trial.toml
sudo install -m 644 PICTURE.png /etc/greetd/zgreeter.png
```

Change `/etc/greetd/zgreeter.toml` to fit, and the command at the end of `zgreeter-session`,
which is for tuigreet.

**Try it first,** without changing the real login. Save your work, as the screen may go black:

```sh
sudo dist/zgreeter-trial
```

It shows up on VT 3. Your session comes back by itself after the right password, or after two
minutes, even if the screen stays black. One wrong password should turn the box red. Not three, because PAM counts
them and locks the account for ten minutes, also for sudo and the lock screen. F1 and
F2 do nothing.

**Then use it,** in `/etc/greetd/config.toml`, from the next restart. Logging out is not enough,
as greetd reads its config only once:

```toml
[default_session]
command = "/usr/local/bin/zgreeter-session"
user = "greeter"
```

If something goes wrong, `journalctl -t zgreeter` says why, and Ctrl+Alt+F2 is a text login.
Pressing F3 twice changes to tuigreet, even if the screen is black. If even the keys do
nothing, press the power button once, which shuts down properly. To go back, put the old
command into `config.toml`.

## Licence

BSD-2-Clause. See [LICENSE](LICENSE).
