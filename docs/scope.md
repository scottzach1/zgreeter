# Scope

**Status:** proposed in #1. The decisions behind it are at the end.

## Goal

A login screen for greetd that looks like the lock screen, so that starting the computer
and unlocking it feel the same. Built for one user on one machine: river with zbspwm, an
RTX 3080 and an Odyssey G9.

## Principles

1. **greetd decides who gets in.** zgreeter only draws and passes on answers. A mistake in
   it must never let anyone in without the password.
2. **There is always a way to log in.** If zgreeter fails, tuigreet takes over.
3. **The password goes to greetd and nowhere else,** and is forgotten as soon as it is sent.
4. **Small.** It runs before anyone has logged in, so every part has to earn its place.
5. **The lock screen is the reference.** hyprlock's own sizes, colours and blur.

## What it does

| Area | What | Milestone |
|---|---|---|
| Look | Blurred wallpaper, clock, picture, name, password box | M1 |
| Other users | F4, or a click on the name, asks for a user name, for half a minute. They get the same session, and a letter instead of the picture | M3 |
| Mouse | The name and the keys at the bottom can be clicked | M3 |
| Login | Straight to the password. Wrong ones and messages from PAM are shown, and another try is possible | M2 |
| Other questions | PAM can ask anything, such as for a new password or a code. Each gets the same box, with its question in it | M2 |
| Screen | Picks the configured mode, since the G9 prefers a wrong one | M2 |
| Fallback | tuigreet | M2 |
| Keys | F1 restarts, F2 shuts down, and F3 changes to tuigreet, each only when pressed twice. A dim line at the bottom of the screen says so | M2 |

## Config

`/etc/greetd/zgreeter.toml`, next to greetd's own. `user` and `session` are required, and
an unknown setting is an error.

```toml
user = "zaci"
session = "river -no-xwayland"
environment = ["XDG_SESSION_TYPE=wayland"]

mode = "5120x1440@120"  # or the screen's own choice, without this line
wallpaper = "/usr/share/backgrounds/falseWallpaper.png"
picture = "/etc/greetd/zgreeter.png"

clock_font = "/usr/share/fonts/TTF/FiraCodeNerdFont-Regular.ttf"
font = "/usr/share/fonts/TTF/DejaVuSans.ttf"
italic_font = "/usr/share/fonts/TTF/DejaVuSans-Oblique.ttf"

# Catppuccin Mocha, with the names from hyprlock-mocha.conf
[colors]
accent = "#cba6f7"
base = "#1e1e2e"
text = "#cdd6f4"
clock = "#cdd6f4"
user = "#a6adc8"
red = "#f38ba8"
green = "#a6e3a1"
```

These are the defaults, except for the first four and `picture`. A wallpaper, picture or
font that cannot be read is left out or replaced, with a line in the log, and does not stop
the login.

## Out of scope

| Not doing | Instead |
|---|---|
| A list of users, and choosing a session | Typing the name, as a list would tell everybody who has an account. The config, and tuigreet for anything unusual |
| Light mode | Not for now. The light wallpaper and darkman's state are in the home folder, which the greeter cannot read |
| Logging in without a password | Not planned |
| Fingerprints and smartcards | Whatever PAM asks is shown, but nothing is made for them |
| Several monitors | There is one here. More should work, but are not tested |
| An on-screen keyboard, screen reader | tuigreet has none of these either |
| Pictures other than PNG | Convert them |
| Packaging | Not for now |

## Known limits

- It takes letters as the keyboard has them, without dead keys or Compose. The keyboard
  layout is cage's, which is US unless `XKB_DEFAULT_LAYOUT` says otherwise.
- Num Lock is off, so the digits of the keypad do nothing until it is pressed.
- The session starts with the mode that zgreeter has set only if the compositor of the
  session keeps it. river does not, so `monitor.sh` still has to set it again.
- The fallback has its own copy of the session command, in `zgreeter-session`.

## Decisions

Proposed in #1. Numbers 1 to 3 were agreed with the user beforehand.

1. **One user,** from the config.
2. **Dark all day** in the first version.
3. **tuigreet stays installed** as the fallback.
4. **cage** is the compositor, see [architecture](architecture.md#compositor).
5. **Words instead of buttons** at the bottom, as the lock screen has no buttons either. They
   name the keys, and can be clicked.
6. **Audience:** personal, as for zbspwm.
