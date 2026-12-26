# For dev/headless.sh. The newest packages, because zgreeter runs on Arch and should notice
# when an update breaks it.
FROM archlinux:base-devel@sha256:754e5935939a70ad97ee24578ecab61bd0d04575d9d6ad0a4063bda57c825d36
RUN pacman -Sy --noconfirm archlinux-keyring \
	&& pacman -Su --noconfirm --needed cage greetd greetd-tuigreet grim imagemagick \
		libxkbcommon python tmux ttf-dejavu ttf-firacode-nerd wlr-randr wtype \
	&& pacman -Scc --noconfirm
