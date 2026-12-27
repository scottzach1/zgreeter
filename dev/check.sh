#!/usr/bin/env bash
# Runs every check that CI runs, in parallel. Usage: dev/check.sh [BASE [CHECK...]]
# BASE is the commit or branch to compare commit messages with. Without a CHECK it runs all.
# The checks are called through the list below.
# shellcheck disable=SC2329
set -uo pipefail
cd "$(dirname "$0")/.." || exit 1

base=${1:-origin/main}
# Installs the toolchain first if needed, so parallel checks do not race to.
rustc --version >/dev/null || exit 1
all=(units session lints format rules dependencies scripts workflows leaks live_secrets commits)
checks=("${@:2}")
[ "${#checks[@]}" -gt 0 ] || checks=("${all[@]}")
for check in "${checks[@]}"; do
	[[ " ${all[*]} " == *" $check "* ]] || {
		echo "there is no check '$check', only: ${all[*]}" >&2
		exit 1
	}
done
# These do not need the tools, and should not fail because of a download.
for check in "${checks[@]}"; do
	[[ " units session lints format " == *" $check "* ]] && continue
	tools=$(dev/tools.sh) || exit 1
	PATH=$tools:$PATH
	break
done
logs=$(mktemp -d)
trap 'rm -r "$logs"' EXIT

lints() { cargo clippy --quiet --all-targets --locked -- -D warnings; }
units() { cargo test --quiet --locked; }
# Logging in with the real greetd. Only CI has to have docker.
session() {
	if [ -z "${CI:-}" ] && ! docker info >/dev/null 2>&1; then
		return 77
	fi
	dev/headless.sh
}
format() { cargo fmt --check; }
rules() { ast-grep test --skip-snapshot-tests && ast-grep scan; }
dependencies() { cargo-deny --locked --all-features check; }
scripts() { shellcheck dev/*.sh dev/demo/*.sh dev/hooks/* dist/zgreeter-session dist/zgreeter-trial dist/arch/PKGBUILD; }
workflows() { actionlint && zizmor --offline --quiet .github; }
leaks() { gitleaks git --no-banner --redact --verbose .; }
# Asks the provider whether a suspected secret works, so it sends nothing
# unless it finds one.
live_secrets() { trufflehog git "file://$PWD" --results=verified --fail --no-update --log-level=0; }
commits() {
	local commit list
	list=$(git rev-list "$base..HEAD") || return 1
	for commit in $list; do
		git log -1 --format=%B "$commit" >"$logs/message" || return 1
		dev/hooks/commit-msg "$logs/message" committed || return 1
	done
}

pids=()
for check in "${checks[@]}"; do
	"$check" >"$logs/$check" 2>&1 &
	pids+=("$!")
done
failed=0
for i in "${!checks[@]}"; do
	wait "${pids[$i]}"
	status=$?
	if [ "$status" = 0 ]; then
		echo "ok    ${checks[$i]}"
	elif [ "$status" = 77 ]; then
		echo "skip  ${checks[$i]}, which needs docker"
	else
		failed=1
		echo "FAIL  ${checks[$i]}"
		sed 's/^/      /' "$logs/${checks[$i]}"
	fi
done
exit "$failed"
