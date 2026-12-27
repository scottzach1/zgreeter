# Security Policy

## Reporting a vulnerability

Report security issues privately using GitHub's **Report a vulnerability** button under the
**Security** tab of the [zgreeter repository](https://github.com/scottzach1/zgreeter/security).
Do **not** open a public issue.

**Never include a real password** in a report or in any attached logs.

Include:

- The version of zgreeter (or commit hash) and your Linux distribution.
- Steps to reproduce the issue, or the affected code path.
- What you expected to happen and what actually happened.
- Any relevant configuration and sanitized log output (`journalctl -t zgreeter`).

## Supported versions

Only the latest release receives security fixes, or the latest `main` while there is no
release yet.

## Response time

zgreeter is maintained by one person in their free time, so there are no promised response
or fix timelines.

## Threat model

See [docs/security.md](docs/security.md) for how zgreeter handles passwords, what it
defends against, and what is outside its threat model.
