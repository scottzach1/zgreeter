# Security

**Status:** agreed in [#1], and built. Reviewed in [#10].

zgreeter runs as the user `greeter`, before anyone has logged in, and is given the login
password.

## What we defend against

| Threat | Response | Issue |
|---|---|---|
| Getting in without the password | greetd asks PAM and starts the session as root. zgreeter has no say in it, and no privileges | [#6] |
| A login screen that was replaced with one that steals the password | The program, its script, config, picture, wallpaper and fonts belong to root, in `/usr/local/bin`, `/etc/greetd` and `/usr/share`. Never in the home folder. The programs that it starts have full paths | [#11] |
| The password in a log, a file or an argument | One type holds it, without `Debug` or `Display`. Errors contain only texts of our own and of PAM. It goes only to greetd's socket | [#4], [#6] |
| The password left in memory | Its buffer never moves or grows, and is overwritten once sent, when cleared, and at the end. The same for the message to greetd. Single letters on their way into it are not overwritten | [#4] |
| The password in a core dump, or read by another program of the user `greeter` | The process cannot be dumped or traced | [#6] |
| Its length being seen | Accepted. The dots show it, as on the lock screen | |
| Being locked out | tuigreet, and then a text login on another VT | [#7] |
| Shutting down by accident | Pressed or clicked twice, within five seconds, and not at all in a trial. The second click is at another place, so a double click does nothing | [#8] |
| Logging in as somebody else | F4 only changes the name that greetd gives to PAM. Each user needs their own password. The login before it is cancelled first, and what was typed is cleared | |
| A password typed as a user name | Asking for a name ends after half a minute without a key. Within that, it is shown, and PAM writes unknown names to the journal, as with any login. Only root and the group `systemd-journal` or `wheel` can read that | |
| Damaged or huge messages from greetd | Limits on size. Control characters are not drawn | [#4], [#6] |
| A damaged picture or font | A limit on the size of pictures, decoders without `unsafe` of our own, and files that only root can write | [#3] |
| Memory errors | No `unsafe` in zgreeter. libxkbcommon and cage are C | [#2] |
| Vulnerable or malicious dependencies | Few of them, locked, from crates.io only, and checked against published advisories | [#2] |

zgreeter uses no network.

## What we do not defend against

- **Root,** or whoever can change files that belong to root.
- **Someone at the machine.** They can restart it, as with the button, or boot something else.
- **cage, greetd and PAM.** zgreeter trusts them. Key presses also pass through the memory of
  cage and of the Wayland library, as codes of keys, and greetd has its own copy. zgreeter
  cannot clear any of these. cage and zgreeter are gone once the session starts.
- **Swap.** The password could be written there in the seconds until it is sent. Locking the
  memory needs `unsafe`.
- **A fake login screen** that a program shows in a session, for example after pretending
  to log out.

## Checks

`dev/check.sh` runs all of these, locally and on every pull request. CI also runs it weekly,
to catch new advisories.

| Check | Tool | What it does not see |
|---|---|---|
| Rust static analysis | Clippy, with stricter lints in `Cargo.toml` and banned functions in `clippy.toml` | Overflow in arithmetic, which panics in a debug build and wraps in a release |
| Our own rules | ast-grep, in `dev/rules` | Deliberate evasion. They catch honest mistakes |
| Dependency advisories, licences and sources | cargo-deny | A malicious release that nobody has reported. Build scripts run unconfined |
| Secrets anywhere in the history | gitleaks, also before each commit | Secrets without a known form |
| Secrets that still work | TruffleHog, which asks the provider when it finds one | The same |
| Workflow mistakes and vulnerabilities | actionlint, zizmor | What the actions do |
| Shell scripts | ShellCheck | |

`dev/tools.sh` downloads the tools at fixed versions, and verifies the programs every
time. The whole project was reviewed in [#10].

[#1]: https://github.com/scottzach1/zgreeter/issues/1
[#2]: https://github.com/scottzach1/zgreeter/issues/2
[#3]: https://github.com/scottzach1/zgreeter/issues/3
[#4]: https://github.com/scottzach1/zgreeter/issues/4
[#6]: https://github.com/scottzach1/zgreeter/issues/6
[#7]: https://github.com/scottzach1/zgreeter/issues/7
[#8]: https://github.com/scottzach1/zgreeter/issues/8
[#10]: https://github.com/scottzach1/zgreeter/issues/10
[#11]: https://github.com/scottzach1/zgreeter/issues/11
