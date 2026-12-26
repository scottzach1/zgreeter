# Security

**Status:** proposed in #1. Nothing here is implemented yet.

zgreeter runs as the user `greeter`, before anyone has logged in, and is given the login
password.

## What we defend against

| Threat | Response | Issue |
|---|---|---|
| Getting in without the password | greetd asks PAM and starts the session as root. zgreeter has no say in it, and no privileges | #6 |
| A login screen that was replaced with one that steals the password | The program, its script, config, picture, wallpaper and fonts belong to root, in `/usr/local/bin`, `/etc/greetd` and `/usr/share`. Never in the home folder | #11 |
| The password in a log, a file or an argument | One type holds it, without `Debug` or `Display`. Errors contain only texts of our own and of PAM. It goes only to greetd's socket | #4, #6 |
| The password left in memory | Its buffer never moves or grows, and is overwritten once sent, when cleared, and at the end. The same for the message to greetd | #4 |
| The password in a core dump or in swap | No core dumps, and nothing else of the same user can read the process. Its memory is locked | #6 |
| Its length being seen | Accepted. The dots show it, as on the lock screen | |
| Being locked out | tuigreet, and then a text login on another VT | #7 |
| Shutting down by accident | Pressed twice, within five seconds | #8 |
| Damaged or huge messages from greetd | Limits on size. Control characters are not drawn | #4, #6 |
| A damaged picture or font | Limits on size, decoders without `unsafe` of our own, and files that only root can write | #3 |
| Memory errors | No `unsafe` in zgreeter. libxkbcommon and cage are C | #2 |
| Vulnerable or malicious dependencies | Few of them, locked, from crates.io only, and checked against published advisories | #2 |

zgreeter uses no network.

## What we do not defend against

- **Root,** or whoever can change files that belong to root.
- **Someone at the machine.** They can restart it, as with the button, or boot something else.
- **cage, greetd and PAM.** zgreeter trusts them. Key presses also pass through the memory of
  cage and of libwayland's replacement in Rust, and greetd keeps its own copy, none of which
  zgreeter can clear. cage and zgreeter are gone once the session starts.
- **A fake login screen** that a program shows in a session, for example after pretending
  to log out.

## Checks

The same tools as zbspwm: Clippy, ast-grep rules, cargo-deny, gitleaks, TruffleHog,
actionlint, zizmor and ShellCheck. #2 adds them, before any other code. The whole
project gets a review before daily use, in #10.
