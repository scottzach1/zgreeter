# Contributing

## For contributors

### Reporting a bug

For security issues, do **not** open a public issue; report them privately as described in
[SECURITY.md](SECURITY.md).

For other bugs, include:

- The version of zgreeter, or the commit hash if built from source.
- Your Linux distribution.
- The versions of `greetd` and `cage`.
- Your graphics card.
- The output of `journalctl -t zgreeter` covering the failure. Read it first to remove
  anything private, and **never** include a password.

### Building and running checks

Build and run the unit tests with Cargo:

```sh
cargo build --locked
cargo test --locked
```

`dev/check.sh` runs everything that CI runs, in parallel:

```sh
dev/check.sh
```

`dev/check.sh` calls `dev/tools.sh` to download the pinned x86_64 Linux tools it needs
(`actionlint`, `ast-grep`, `cargo-deny`, `gitleaks`, `shellcheck`, `trufflehog`, `zizmor`)
into `${XDG_CACHE_HOME:-$HOME/.cache}/zgreeter-tools/bin`, verifying the SHA-256 checksum
of an archive when it is downloaded, and that of every program on every run. `units`,
`session`, `lints` and `format` do not need them.

The `session` check runs `dev/headless.sh` against the real `greetd`, PAM, `cage`, and
`tuigreet` in containers and needs Docker. If Docker is not available, `dev/check.sh` skips
`session` locally.

To run only specific checks, pass the base ref (used for checking commit messages,
defaulting to `origin/main`) followed by the check names:

```sh
dev/check.sh origin/main units lints
```

Available checks: `units`, `session`, `lints`, `format`, `rules`, `dependencies`,
`scripts`, `workflows`, `leaks`, `live_secrets`, `commits`.

If you change how the login screen looks, re-run `dev/demo/record.sh` (needs Docker and
`ffmpeg`) to update the animations in `docs/media/`.

### Installing by hand

For trying a change on a real screen, or for another distribution. If the package is
installed too, remember that `/usr/local/bin` comes first in `PATH`.

You need `git`, a C compiler, current stable Rust and `libxkbcommon` to build, and `greetd`,
`cage`, `tuigreet`, `polkit`, DejaVu Sans and FiraCode Nerd Font to run it. On Arch:

```sh
sudo pacman -S --needed git base-devel rust libxkbcommon greetd cage greetd-tuigreet polkit ttf-dejavu ttf-firacode-nerd
```

The scripts in `dist/` expect systemd, a user named `greeter`, and `cage`, `tuigreet`,
`greetd`, `pkill` and `chvt` in `/usr/bin`. Everything that `greeter` runs or reads must
belong to `root` and be writable only by `root`, never in a home directory. Otherwise any
program running as your normal user could swap it for one that steals the password.

```sh
cargo build --release --locked
sudo install -m 755 -t /usr/local/bin target/release/zgreeter dist/zgreeter-session
```

Only the first time, as it overwrites your settings:

```sh
sudo install -m 644 -t /etc/greetd dist/zgreeter.toml dist/zgreeter-trial.toml
```

Then go on with [Configure](README.md#configure) in the README, but run
`sudo dist/zgreeter-trial` to try it, and use `/usr/local/bin/zgreeter-session` in
`/etc/greetd/config.toml`. To uninstall, put the old `config.toml` back **first**, and then
delete these files.

### Pull requests

1. Fork the repository and branch from `main` as `type/short-name`, for example
   `feat/login`.
2. Commit in small steps that each build and pass the tests.
3. Run `dev/check.sh` — it must pass before review.
4. Open a pull request that links its issue. Its title follows the commit subject format
   below.

Contributors do not need to sign commits with GPG; the maintainer takes care of signing
when landing changes.

### Commit messages

Commits follow [Conventional Commits](https://www.conventionalcommits.org):
`type(scope): summary`. Use the imperative, no full stop, and at most 72 characters,
followed by a blank line.

Every commit has a body with three parts:

1. **What changed and why**, including anything a reader would not expect.
2. **`Testing:`** (at the start of a line) — how it was verified: the commands run, what
   they showed, and what was not tested. Only list checks that were really done.
3. **The issue**, as `Refs #12`, or `Closes #12` when the commit finishes it. Separate
   several with commas, as in `Refs #12, #13`, but give each `Closes` its own line. GitHub
   closes only the first issue in a list.

```
fix(greetd): cancel the login after a wrong password

greetd keeps a login that failed, and refuses to start another one until it
is cancelled. So a second try always failed. Cancel first.

Testing: two wrong passwords and then the right one, against the real greetd
in a headless cage. Not tested on real hardware.

Refs #6
```

| Type | For |
|---|---|
| `feat` | New behaviour |
| `fix` | Corrected behaviour |
| `perf` | Same behaviour, faster or lighter |
| `refactor` | Same behaviour, different code |
| `test` | Tests only |
| `docs` | Documentation only |
| `build` | Cargo, toolchain, packaging |
| `ci` | GitHub Actions |
| `chore` | Anything else that does not change behaviour |
| `revert` | Undoing an earlier commit |

| Scope | For |
|---|---|
| `core` | Everything in the `zgreeter-core` crate (`crates/core`) |
| `look` | Drawing the login screen |
| `wayland` | The window, the keyboard, the mouse and the screen mode |
| `greetd` | Talking to greetd, starting, and falling back to tuigreet |
| `dev` | Development scripts and hooks |
| `deps` | Dependency updates |

Leave the scope out when a change is project-wide. If it needs two scopes, it is probably
two commits. Mark a breaking change with `!`, as in `feat(core)!:`, and explain it in a
`BREAKING CHANGE:` footer, which the hook also requires.

Hooks in `dev/hooks/` check the commit message (`commit-msg`) and scan staged changes for
secrets with `gitleaks` (`pre-commit`) before each commit. Set them up once per clone:

```sh
git config core.hooksPath dev/hooks
dev/tools.sh
```

During local development, `dev/hooks/commit-msg` allows temporary `fixup!`, `squash!`,
`amend!`, and `Merge ` subjects; `dev/check.sh`'s `commits` check enforces the final format
on every commit in the branch.

### Adding rules for recurring mistakes

When a mistake turns up that could happen again, add a rule for it with the fix:

1. Use a Clippy lint if one exists, in `Cargo.toml`.
2. To ban a function or type everywhere, use `disallowed-methods` or `disallowed-types` in
   `clippy.toml`.
3. For a pattern, or a rule for one crate, add an ast-grep rule in `dev/rules` with good
   and bad examples in `dev/rule-tests`.

The message must say why, and what to do instead. To make an exception, silence the rule on
that line and give the reason.

## For the maintainer

- Sign every commit on `main` with GPG. When landing a contributor's branch, rebase and
  re-sign the commits onto `main`.
- Before landing a change, review the full diff locally with Gemini Neon, or Claude Fable
  when Neon is not available, and deal with the findings.
- Once approved, rebase onto `main`, push the branch again, then fast-forward `main` and
  push it. GitHub marks the pull request as merged:

```sh
git switch main && git merge --ff-only feat/login && git push
```

Do not use GitHub's merge button. Its rebase option recreates the commits without their GPG
signatures.

Feature branches may be force-pushed freely. GitHub refuses to rewrite or delete `main`, and
only accepts commits on which `checks` and `tests` have passed.

### Releasing

1. Set the version in `Cargo.toml` and `pkgver` in `dist/arch/PKGBUILD`, with `pkgrel=1`, and
   write `docs/release-notes/vX.Y.Z.md`.
2. Once that is on `main`, push a signed tag `vX.Y.Z`, and publish a release with the notes.
3. The `package` workflow builds the package, installs it in a clean container, and adds it
   to the release. Check that the download in the README works, which can take a minute.
   The download link in the notes names the version, as `latest` will be another one later.

If an update of Arch breaks the package, raise `pkgrel`, and start the workflow by hand with
the same tag.
