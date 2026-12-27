# Security

`zgreeter` runs as the unprivileged `greeter` user before anyone has logged in, and handles
the login password. To report a security issue privately, see [SECURITY.md](../SECURITY.md).

## What we defend against

| Threat | Response |
|---|---|
| Getting in without the password | `greetd` talks to PAM and starts the session as root. `zgreeter` has no say in authentication and no elevated privileges |
| A login screen replaced with one that steals the password | The binary, wrapper script, config, picture, wallpaper, and fonts belong to `root` and live in `/usr/bin` (or `/usr/local/bin`), `/etc/greetd`, and `/usr/share`, never in a home directory. All external programs started by `zgreeter` and `zgreeter-session` use full paths |
| The password leaking into a log, file, or command-line argument | One type (`Secret`) holds it, with no `Debug`, `Display`, or `Clone`. Errors contain only zgreeter's own text and PAM messages. The password is sent only over `greetd`'s Unix socket |
| The password left in process memory | `Secret`'s 1024-byte buffer stays at a fixed heap address, never moves or grows, and is overwritten with zeros when characters are deleted, when cleared, once sent, and on drop. The `greetd` message buffer is pre-sized to avoid reallocation and zeroized on drop. Single characters on their way from `xkbcommon` into `Secret` are not overwritten |
| The password in a core dump, or read by another process running as `greeter` | On startup, `zgreeter` marks itself non-dumpable (`PR_SET_DUMPABLE = 0`) and sets `RLIMIT_CORE` to 0, preventing core dumps and ptrace by the same user |
| Password length being seen on screen | Accepted: the dots show the character count (capped at 20 visible dots), matching hyprlock |
| Being locked out | Automatic fallback to `tuigreet`, `F3` twice to switch to `tuigreet` manually, and `Ctrl+Alt+F2` for a text login on another VT |
| Restarting or shutting down by accident | Requires pressing or clicking twice within five seconds, and does nothing in a trial. The confirmation text appears higher up on the screen than the bottom label, so a double-click in place does nothing |
| Logging in as somebody else | `F4` only changes the username passed to `greetd` and PAM. Each user still needs their own password. The previous pending login is cancelled first and any typed secret is cleared |
| A password accidentally typed as a username | Username entry times out back to the default user after 30 seconds without a key. While active, the typed name is visible, and PAM logs unknown usernames to the journal (as with any login); only `root` and members of `systemd-journal` or `wheel` can read the journal |
| Damaged or oversized messages from `greetd` | Message size is capped at 64 KiB, prompts at 40 characters, and PAM messages at 1000 bytes and 3 wrapped lines. Control characters and Unicode bidirectional/zero-width formatting characters are stripped before drawing |
| A damaged picture or font | PNG dimensions are capped at 16384×16384, decoders run with no `unsafe` in zgreeter's own code, and the files are only writable by `root` |
| Memory errors | `#![forbid(unsafe_code)]` across zgreeter's own crates. `libxkbcommon`, `cage`, and some Rust dependencies still contain unsafe code |
| Vulnerable or malicious dependencies | Small dependency set, locked in `Cargo.lock`, restricted to crates.io, and checked against published advisories |

`zgreeter` uses no network.

## What we do not defend against

- **Root,** or anyone who can modify files owned by root.
- **Someone physically at the machine.** They can restart it, press the power button, or
  boot something else.
- **`cage`, `greetd`, and PAM.** `zgreeter` trusts them. Key presses also pass through the
  memory of `cage` and `wayland-client` as keycodes, and `greetd` keeps its own copy of the
  password. `zgreeter` cannot clear any of those. `cage` and `zgreeter` exit once the
  session starts.
- **Swap.** The password could be paged out to swap during the seconds before it is sent.
  Locking memory (`mlock`) would require `unsafe`.
- **A fake login screen** shown by a program inside an already-running session, for example
  after pretending to log out.

## Checks

`dev/check.sh` runs all of these locally, and GitHub Actions runs them on pull requests,
pushes to `main`, and weekly (to catch newly published advisories and Arch package updates).

| Check | Tool | What it does not see |
|---|---|---|
| Rust static analysis | Clippy, with stricter lints in `Cargo.toml` and banned blocking calls in `clippy.toml` | Integer overflow, which panics in debug builds and wraps in release builds |
| Architectural rules | ast-grep, in `dev/rules` | Deliberate evasion; they catch honest mistakes |
| Dependency advisories, licences, and sources | cargo-deny | A malicious release that nobody has reported yet; build scripts run unconfined |
| Secrets anywhere in git history | gitleaks (also run before each commit via git hook) | Secrets without a recognized format |
| Live secrets | TruffleHog, which queries the provider when it finds a candidate | Same |
| Workflow mistakes and vulnerabilities | actionlint, zizmor | Behaviour inside the actions themselves |
| Shell scripts | ShellCheck | |

`dev/tools.sh` downloads these tools at fixed versions. It verifies the SHA-256 checksum of an
archive when it is downloaded, and that of every program on every run.
