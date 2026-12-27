# Scope

## Goal

A small Wayland login screen for [greetd](https://git.sr.ht/~kennylevinsen/greetd) that
matches [hyprlock](https://github.com/hyprwm/hyprlock)'s look, so starting the computer and
unlocking it feel the same. It was originally built for a single-user Wayland desktop
running `river` on an NVIDIA RTX 3080 and a Samsung Odyssey G9 monitor, and stays focused on
that simple model.

## Principles

1. **greetd decides who gets in.** zgreeter only draws and passes on answers. A mistake in
   it must never let anyone in without the password.
2. **There is always a way to log in.** If zgreeter fails, `tuigreet` takes over.
3. **The password goes to greetd and nowhere else,** and is overwritten as soon as it is
   sent.
4. **Small.** It runs before anyone has logged in, so every part has to earn its place.
5. **hyprlock is the visual reference.** Everything is drawn the way hyprlock 0.9.8 draws it.
   The sizes and positions are those of the author's own hyprlock config.

## What it does

| Area | What |
|---|---|
| Look | Blurred wallpaper, clock, round user picture, name, password box |
| Other users | `F4`, or a click on the name, asks for a user name (up to 32 characters, timing out after 30 seconds without input). Other users get the same session, and their initial letter in place of the picture when a picture is configured |
| Mouse | The name and the labels along the bottom can be clicked |
| Login | Straight to the password for the configured user. Wrong passwords and messages from PAM are shown, and another try is possible |
| Other questions | PAM can ask anything, such as for a new password or a verification code. Each gets the same box, with its prompt in it |
| Screen | Optionally asks the compositor for a configured display mode, for monitors whose preferred EDID mode is not the desired one |
| Fallback | `tuigreet` |
| Keys | `F1` restarts, `F2` shuts down, and `F3` switches to `tuigreet`, each only when pressed twice within five seconds. A dim line at the bottom of the screen lists them |

## Config

`/etc/greetd/zgreeter.toml`, next to greetd's own config. `user` and `session` are required,
and an unknown setting is an error.

```toml
user = "robin"
session = "sway"
environment = ["XDG_SESSION_TYPE=wayland"]

mode = "2560x1440@144"  # or the screen's own choice, without this line
wallpaper = "/usr/share/backgrounds/mountains.png"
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

The values above for `clock_font`, `font`, `italic_font`, and `[colors]` are the defaults.
`user` and `session` are required; `environment` defaults to `[]`; `mode`, `wallpaper` and
`picture` are optional and unset by default. `mode` accepts `WIDTHxHEIGHT` (highest supported
refresh rate) or `WIDTHxHEIGHT@HZ` (highest supported refresh rate up to `HZ`).

A wallpaper, picture, or font that cannot be read is left out or replaced, with a line in
the log, and does not stop login. Without a wallpaper, the background is the colour `base`.

## Out of scope

| Not doing | Instead |
|---|---|
| A list of users, and choosing a session | Typing the name (`F4`), since a user list reveals every account on the machine. Configure the default session in `zgreeter.toml`, or switch to `tuigreet` (`F3` twice) for anything unusual |
| Automatic light/dark mode | Colours are configurable via `[colors]`, with a dark default. Per-user theme state and wallpapers typically live in home directories that the `greeter` user cannot read |
| Logging in without a password | Configure auto-login in `greetd` directly if wanted |
| Dedicated UI for fingerprints and smartcards | Whatever PAM asks is shown in and below the box, but nothing special is built for them |
| Multi-monitor layouts | Built and tested for a single monitor; more may work, but are untested |
| An on-screen keyboard or screen reader | Not implemented (`tuigreet` has none of these either) |
| Image formats other than PNG | Convert images to PNG |
| A package for a distribution | Building from source |

## Known limits

- Letters come straight from the XKB keymap, without dead keys or Compose sequences. The
  keyboard layout comes from `cage`, which uses US unless `XKB_DEFAULT_LAYOUT` is set, for
  example in `/etc/environment`.
- Num Lock starts off, so keypad digits do nothing until Num Lock is pressed.
- The session keeps the display mode that zgreeter sets only if the session's compositor
  preserves it. Compositors that configure outputs themselves (such as `river`) still need
  to set their own mode on startup.
- The fallback `tuigreet` uses `session` only if it is on one line, in double quotes, without
  a backslash or a comment. Otherwise it offers the installed sessions. It ignores
  `environment` and only sets `XDG_SESSION_TYPE=wayland`.

## Decisions

1. **One default user** from the config, with `F4` or a click on the name to switch users.
2. **Dark colours by default**, configurable statically in `zgreeter.toml` without reading
   per-user theme state.
3. **`tuigreet` stays installed** as the fallback.
4. **`cage`** is the compositor; see [architecture](architecture.md#compositor).
5. **Words instead of buttons** at the bottom, matching hyprlock's lack of buttons. They
   name the keys and can also be clicked.
