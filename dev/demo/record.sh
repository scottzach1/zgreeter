#!/usr/bin/env bash
# Records the animations of the README: real logins with greetd and PAM, in a container without
# a screen, as a made-up user. Usage: dev/demo/record.sh
# Needs docker and ffmpeg.
set -euo pipefail
cd "$(dirname "$0")/../.."
cargo build --quiet --release --locked --bin zgreeter
docker build --quiet --tag zgreeter-headless - <dev/headless.Dockerfile >/dev/null
frames=$(mktemp -d)
trap 'rm -rf "$frames"' EXIT

record() {
	mkdir "$frames/$1"
	docker run --rm --init --network none --user 0 \
		--volume "$PWD:/src:ro" --volume "$frames/$1:/frames" --workdir /src \
		zgreeter-headless timeout 60 dev/demo/record-inside.sh "$1" "$(id -u)"
	# The first list has the real times between the frames.
	ffmpeg -v error -y -f concat -safe 0 -i "$frames/$1/list" -vf "fps=15,scale=960:-1:flags=lanczos" \
		-c:v libwebp_anim -quality 80 -compression_level 6 -loop 0 "docs/media/$1.webp"
}
record login &
login=$!
record other-user &
other=$!
# Both have to end before their frames are deleted.
failed=0
wait "$login" || failed=1
wait "$other" || failed=1
[[ $failed == 0 ]] || exit 1
ls -l docs/media/{login,other-user}.webp
