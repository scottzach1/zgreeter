#!/usr/bin/env bash
# Tests logging in with the real greetd, PAM, cage and tuigreet, in a container without a
# screen. Needs docker. Usage: dev/headless.sh [FOLDER]
# FOLDER gets the screenshots.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --quiet --release --locked --bin zgreeter --example click
shots=${1:-$(mktemp -d)}
mkdir -p "$shots"
docker build --quiet --tag zgreeter-headless - <dev/headless.Dockerfile >/dev/null
# Each part has its own container, so they run at the same time.
parts=(login power locked zgreeter-ABRT zgreeter-KILL cage-SEGV config no-cage no-looks trial text other mouse)
pids=()
for part in "${parts[@]}"; do
	# SYS_PTRACE, to look for the password in the memory of zgreeter. The limit of 1 keeps the
	# computer from collecting a crash report of cage, which can take longer than the test waits.
	docker run --rm --init --network none --cap-add SYS_PTRACE --ulimit core=1 \
		--volume "$PWD:/src:ro" --volume "$shots:/shots" --workdir /src \
		zgreeter-headless timeout 60 dev/headless-inside.sh "$part" &
	pids+=("$!")
done
status=0
for index in "${!parts[@]}"; do
	if wait "${pids[$index]}"; then
		echo "ok    ${parts[$index]}"
	else
		echo "FAIL  ${parts[$index]}"
		status=1
	fi
done
[[ -n ${1:-} ]] || rm -rf "$shots"
exit "$status"
