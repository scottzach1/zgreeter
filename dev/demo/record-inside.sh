#!/usr/bin/env bash
# The part of dev/demo/record.sh that runs in the container, as root. It changes /etc and the
# users, so it refuses to run anywhere else. Usage: record-inside.sh PART OWNER
set -euo pipefail
[[ -e /.dockerenv && $(id -u) == 0 ]] || {
	echo "record: this belongs in a container, use dev/demo/record.sh" >&2
	exit 1
}
part=$1 owner=$2
runtime=/run/greeter
password=correct-horse

# Stand-ins for systemd, which does not run here, and for the session.
rm -f /usr/bin/systemd-cat
printf '#!/bin/sh\nshift 2\nexec "$@" >/dev/null 2>&1\n' >/usr/bin/systemd-cat
printf '#!/bin/sh\ntouch /tmp/session\nsleep 60\n' >/usr/local/bin/demo-session
chmod 755 /usr/bin/systemd-cat /usr/local/bin/demo-session
# A container may not raise limits.
sed -i '/pam_limits/d' /etc/pam.d/system-auth
install -m 755 target/release/zgreeter dist/zgreeter-session /usr/local/bin/
for user in robin alex; do
	useradd --create-home "$user"
	echo "$user:$password" | chpasswd
done

# Drawn here, so that nobody else has rights to them.
magick -size 1280x720 gradient:'#2b2a6b-#f08a72' \
	-fill '#ffd9a0' -draw 'circle 930,420 930,350' \
	-fill '#7a4a86' -draw 'polygon 0,520 220,330 430,500 640,300 900,520 1100,380 1280,500 1280,720 0,720' \
	-fill '#3b2a63' -draw 'polygon 0,620 300,470 560,640 820,500 1280,650 1280,720 0,720' /usr/share/wallpaper.png
magick -size 256x256 xc:'#89b4fa' -fill '#1e1e2e' \
	-draw 'polygon 60,120 70,40 120,85' -draw 'polygon 196,120 186,40 136,85' -draw 'circle 128,145 128,70' \
	-fill '#f9e2af' -draw 'circle 100,135 100,121' -draw 'circle 156,135 156,121' \
	-fill '#1e1e2e' -draw 'ellipse 100,135 4,12 0,360' -draw 'ellipse 156,135 4,12 0,360' \
	-fill '#f38ba8' -draw 'polygon 120,160 136,160 128,170' /etc/greetd/zgreeter.png
cat >/etc/greetd/zgreeter.toml <<-'TOML'
	user = "robin"
	session = "demo-session"
	mode = "1280x720"
	wallpaper = "/usr/share/wallpaper.png"
	picture = "/etc/greetd/zgreeter.png"
TOML
# A time zone in which it is morning.
hours=$((10#$(date -u +%H) - 9))
zone=$(printf 'Etc/GMT%+d' "$((hours > 12 ? hours - 24 : hours))")
cat >/etc/greetd/config.toml <<-TOML
	[terminal]
	vt = "none"
	[default_session]
	command = "env TZ=$zone WLR_BACKENDS=headless WLR_LIBINPUT_NO_DEVICES=1 WLR_RENDERER=pixman XDG_RUNTIME_DIR=$runtime zgreeter-session"
	user = "greeter"
TOML
install -d -m 700 -o greeter -g greeter "$runtime"

export XDG_RUNTIME_DIR=$runtime WAYLAND_DISPLAY=wayland-0
tmux new-session -d -s greetd "greetd"
until [[ $(grim -t ppm - 2>/dev/null | magick - -format '%wx%h' info: 2>/dev/null) == 1280x720 ]]; do sleep 0.1; done
sleep 1
# There is no keyboard until the first key, which is lost.
wtype -k Escape
sleep 0.5

record() {
	local number=0 last now name
	last=$(date +%s%N)
	while grim -t ppm "/frames/next" 2>/dev/null; do
		now=$(date +%s%N)
		[[ $number == 0 ]] || echo "duration $(((now - last) / 1000000))ms" >>/frames/list
		name=$(printf '%04d.ppm' "$number")
		mv /frames/next "/frames/$name"
		echo "file $name" >>/frames/list
		last=$now number=$((number + 1))
		sleep 0.04
	done
	# ffmpeg only keeps the last duration if the picture is named once more.
	printf 'duration 800ms\nfile %s\n' "$name" >>/frames/list
}
types() {
	local index
	for ((index = 0; index < ${#1}; index++)); do
		wtype -- "${1:index:1}"
		sleep 0.09
	done
}
record &
sleep 1
case $part in
	login)
		types not-this-one
		sleep 0.3
		wtype -k Return
		sleep 4
		;;
	other-user)
		wtype -k F4
		sleep 1.2
		types alex
		sleep 0.6
		wtype -k Return
		sleep 1.5
		;;
esac
types "$password"
sleep 0.4
wtype -k Return
for _ in {1..50}; do [[ -e /tmp/session ]] && break; sleep 0.1; done
[[ -e /tmp/session ]] || { echo "record $part: the login did not work" >&2; exit 1; }
wait
chown -R "$owner" /frames
