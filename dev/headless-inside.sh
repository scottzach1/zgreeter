#!/usr/bin/env bash
# The part of dev/headless.sh that runs in the container, as root. It changes /etc and the
# users, so it refuses to run anywhere else. Usage: dev/headless-inside.sh PART
set -euo pipefail
[[ -e /.dockerenv && $(id -u) == 0 ]] || {
	echo "headless: this belongs in a container, use dev/headless.sh" >&2
	exit 1
}
cd "$(dirname "$0")/.."
part=$1
set -E
trap 'echo "headless $part: line $LINENO failed" >&2' ERR

password='Tr0ub "4\dor&3'
log=/var/log/zgreeter
runtime=/run/greeter
shots=/shots
mkdir -p "$shots"

fail() {
	echo "headless $part: $1" >&2
	cat "$log" >&2
	tmux capture-pane -p -t greetd >&2 || true
	exit 1
}
# Tries a check for up to five seconds.
eventually() {
	local what=$1
	shift
	for _ in {1..50}; do
		"$@" 2>/dev/null && return
		sleep 0.1
	done
	fail "$what"
}

# Stand-ins for systemd, which does not run here.
rm -f /usr/bin/systemd-cat
cat >/usr/bin/systemd-cat <<-'SH'
	#!/bin/sh
	shift 2
	exec "$@" >>/var/log/zgreeter 2>&1
SH
rm -f /usr/bin/systemctl
cat >/usr/bin/systemctl <<-'SH'
	#!/bin/sh
	echo "$@" >>/tmp/power
	[ ! -e /tmp/power-fails ]
SH
cat >/usr/local/bin/test-session <<-'SH'
	#!/bin/sh
	echo "$(id -un) $XDG_SESSION_TYPE $1" >>/tmp/session
	until [ -e /tmp/end ]; do sleep 0.1; done
SH
chmod 755 /usr/local/bin/* /usr/bin/systemctl /usr/bin/systemd-cat

# A container may not raise limits.
sed -i '/pam_limits/d' /etc/pam.d/system-auth
# Installed as on a real system.
install -m 755 target/release/zgreeter dist/zgreeter-session /usr/local/bin/
add_user() {
	useradd --create-home "$1"
	echo "$1:$2" | chpasswd
}
add_user me "$password"
cat >/etc/greetd/zgreeter.toml <<-'TOML'
	user = "me"
	session = "test-session 'two words'"
	environment = ["XDG_SESSION_TYPE=wayland"]
	mode = "5120x1440@120"
TOML
cat >/etc/greetd/config.toml <<-TOML
	[terminal]
	vt = "none"
	[default_session]
	command = "env WLR_BACKENDS=headless WLR_LIBINPUT_NO_DEVICES=1 WLR_RENDERER=pixman XDG_RUNTIME_DIR=$runtime zgreeter-session"
	user = "greeter"
TOML
install -d -m 700 -o greeter -g greeter "$runtime"
touch "$log" /tmp/session /tmp/power
chmod 666 "$log" /tmp/session /tmp/power

as_greeter() { XDG_RUNTIME_DIR=$runtime WAYLAND_DISPLAY=wayland-0 "$@"; }
zgreeter_pid() { pgrep -x zgreeter; }
shot() { as_greeter grim "$shots/$1.png"; }
# The colour at a place on the screen, which has to be 5120x1440.
colour() { as_greeter grim -g "$1 1x1" -t ppm - | magick - -format '%[hex:p{0,0}]' info:; }
# In the middle of the upper edge of the box.
outline() { [[ $(colour 2560,714) == "$1" ]]; }
accent=CBA6F7 red=F38BA8 green=A6E3A1
sessions() { [[ $(wc -l </tmp/session) == "$1" ]]; }
screen_says() { [[ $(tmux capture-pane -p -t greetd) == *"$1"* ]]; }
click() { as_greeter target/release/examples/click 5120 1440 "$@"; }
typed() { as_greeter wtype "$@"; }

start() {
	rm -f /tmp/end
	tmux new-session -d -x 120 -y 40 -s greetd "greetd 2>>$log"
}
# There is no keyboard until the first key, which is lost.
ready() {
	eventually "it does not ask" outline $accent
	typed -k Escape
	sleep 0.3
}
# Waits until the session is over and zgreeter is back.
log_out() {
	touch /tmp/end
	ready
	rm /tmp/end
}
stop() {
	tmux kill-session -t greetd 2>/dev/null || true
	pkill -x greetd || true
	eventually "greetd does not end" bash -c '! pgrep -x "greetd|cage|zgreeter|tuigreet"'
	rm -rf "${runtime:?}"/* /run/faillock/me
}
# With the session from the config, unless it is told another one.
tuigreet_logs_in() {
	local expected="me wayland ${1:-two words}"
	eventually "tuigreet does not start" pgrep -x tuigreet
	eventually "tuigreet shows nothing" screen_says Username
	tmux send-keys -t greetd -l me
	tmux send-keys -t greetd Enter
	eventually "tuigreet does not ask for the password" screen_says Password
	tmux send-keys -t greetd -l "$password"
	tmux send-keys -t greetd Enter
	eventually "tuigreet cannot log in" sessions 1
	[[ $(cat /tmp/session) == "$expected" ]] || fail "the wrong session: $(cat /tmp/session)"
}

case $part in
	# A wrong password, the right one, and again after logging out.
	login)
		start
		ready
		shot ready
		typed wrong
		sleep 0.2
		shot typed
		typed -k Return
		eventually "it does not check" outline $green
		eventually "a wrong password is not shown" outline $red
		sleep 0.5
		shot failed
		sessions 0 || fail "a wrong password started a session"
		# greetd would log a try with an empty password.
		tries=$(grep -c AUTH_ERR "$log")
		typed xy -k Escape -k Return
		sleep 3
		[[ $(grep -c AUTH_ERR "$log") == "$tries" ]] || fail "Enter alone was taken for a password"
		pid=$(zgreeter_pid)
		grep -q "core file size *0 *0" "/proc/$pid/limits" || fail "it can dump its memory"
		[[ $(stat -c %U "/proc/$pid/mem") == root ]] || fail "others of the same user can read its memory"
		typed "$password"x -k BackSpace
		python3 dev/find-in-memory.py "$pid" "$password" || fail "the test does not find a password that is there"
		kill -STOP "$(pgrep -x greetd | head -1)"
		typed -k Return
		sleep 0.5
		if python3 dev/find-in-memory.py "$pid" "$password"; then fail "the password stays in memory"; fi
		kill -CONT "$(pgrep -x greetd | head -1)"
		eventually "the session does not start" sessions 1
		[[ $(cat /tmp/session) == "me wayland two words" ]] || fail "the wrong session: $(cat /tmp/session)"
		if pgrep -x "zgreeter|cage|tuigreet"; then fail "the greeter is still there"; fi

		log_out
		as_greeter wlr-randr --output HEADLESS-1 --custom-mode 1920x1080
		sized() { [[ $(as_greeter grim - | magick identify -format %wx%h -) == 1920x1080 ]]; }
		eventually "the screen has another size" sized
		sleep 0.5
		shot small
		typed "$password" -k Return
		eventually "the second session does not start" sessions 2
		;;
	# Restarting and shutting down.
	power)
		start
		ready
		typed -k F2 a -k F2 -k F1
		sleep 0.3
		[[ ! -s /tmp/power ]] || fail "one press was enough"
		shot restart
		touch /tmp/power-fails
		typed -k F1
		eventually "it does not restart" grep -q reboot /tmp/power
		sleep 0.5
		shot power-failed
		typed -k F2 -k F2
		eventually "it does not shut down" grep -q poweroff /tmp/power
		;;
	# An account that is locked after too many tries.
	locked)
		start
		for _ in 1 2 3; do
			ready
			typed wrong -k Return
			eventually "a wrong password is not shown" outline $red
			sleep 0.5
			typed x -k Escape
		done
		typed "$password" -k Return
		eventually "a locked account is not shown" outline $red
		sleep 0.5
		shot locked
		sessions 0 || fail "a locked account logged in"
		;;
	# A crash during a login.
	zgreeter-ABRT | zgreeter-KILL | cage-SEGV)
		start
		ready
		kill -"${part#*-}" "$(pgrep -x "${part%%-*}")"
		tuigreet_logs_in
		;;
	# The config as it is installed, before anybody has filled it in.
	config)
		cp dist/zgreeter.toml /etc/greetd/zgreeter.toml
		mkdir -p /usr/share/wayland-sessions
		rm -f /usr/share/wayland-sessions/*
		printf '[Desktop Entry]\nName=Test\nExec=test-session installed\n' \
			>/usr/share/wayland-sessions/test.desktop
		start
		tuigreet_logs_in installed
		grep -q "user is empty" /var/log/zgreeter || fail "zgreeter ended for another reason"
		;;
	# cage is not installed, or cannot start.
	no-cage)
		rm /usr/bin/cage
		start
		tuigreet_logs_in
		;;
	# No pictures and no fonts.
	no-looks)
		cat >>/etc/greetd/zgreeter.toml <<-'TOML'
			wallpaper = "/nowhere.png"
			picture = "/etc/passwd"
			clock_font = "/nowhere"
			font = "/nowhere"
			italic_font = "/etc/passwd"
		TOML
		start
		ready
		typed "$password" -k Return
		eventually "it cannot log in" sessions 1
		;;
	# Another user, and back to the usual one.
	other)
		add_user you other
		start
		ready
		typed half -k F4 you
		sleep 0.3
		shot name
		typed -k Return
		sleep 0.5
		shot other
		typed "$password" -k Return
		eventually "the password of somebody else is not refused" outline $red
		sleep 0.5
		typed other -k Return
		eventually "another user cannot log in" sessions 1
		[[ $(cat /tmp/session) == "you wayland two words" ]] || fail "the wrong session: $(cat /tmp/session)"
		log_out
		typed -k F4 yo -k Escape -k Escape
		sleep 0.5
		typed "$password" -k Return
		eventually "the usual user cannot log in" sessions 2
		[[ $(tail -1 /tmp/session) == "me "* ]] || fail "the wrong session: $(cat /tmp/session)"
		;;
	# The same with the mouse. The places are those of the texts, from the shots.
	mouse)
		start
		ready
		# On the picture, and next to the name.
		click 2560 548
		click 2700 640
		shot arrow
		typed "$password" -k Return
		eventually "a click beside everything does something" sessions 1
		log_out
		for x in 2400 2500; do
			click $x 1400 2
			sleep 0.3
			shot "click-$x"
			[[ ! -s /tmp/power ]] || fail "a double click was enough"
			typed -k Escape
		done
		click 2500 1400
		sleep 0.3
		click 2560 1350
		eventually "it does not shut down" grep -q poweroff /tmp/power
		add_user you other
		click 2560 640
		sleep 0.3
		shot click-name
		typed you -k Return
		sleep 0.5
		typed other -k Return
		eventually "another user cannot log in" sessions 2
		;;
	# tuigreet, because the user wants it.
	text)
		start
		ready
		typed -k F3
		sleep 0.3
		pgrep -x zgreeter >/dev/null || fail "one press was enough"
		typed -k F3
		tuigreet_logs_in
		;;
	# The right password only shows a text, and nothing restarts. Then it is over.
	trial)
		sed -i 's/zgreeter-session/& --trial/' /etc/greetd/config.toml
		start
		ready
		typed -k F1 -k F1 -k F2 -k F2
		sleep 0.5
		[[ ! -s /tmp/power ]] || fail "the trial restarts"
		typed "$password" -k Return
		eventually "the trial does not work" outline $green
		sleep 0.5
		shot works
		eventually "the trial does not end" bash -c '! pgrep -x "greetd|cage|zgreeter|tuigreet"'
		sessions 0 || fail "the trial started a session"
		;;
	*)
		fail "there is no part '$part'"
		;;
esac
stop

if grep -qF -e "$password" -e Tr0ub "$log"; then fail "the password is in the log"; fi
