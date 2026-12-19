#!/bin/sh
# setup.sh install PACKAGE | remove
# Plasma's lock screen takes its looks from a "shell package". Which one is told to
# KWin alone, as it starts the lock screen; the desktop keeps Plasma's own.
set -eu
id=io.github.kyr4l.ecam.lock
conf=${XDG_CONFIG_HOME:-$HOME/.config}/systemd/user/plasma-kwin_wayland.service.d
case ${1:-} in
install)
    kpackagetool6 -t Plasma/Shell -u "$2" || kpackagetool6 -t Plasma/Shell -i "$2"
    mkdir -p "$conf"
    printf '[Service]\nEnvironment=PLASMA_DEFAULT_SHELL=%s\n' "$id" > "$conf/ecam-lockscreen.conf"
    echo "Log out and in again, then choose ECAM in System Settings, Screen Locking, Configure Appearance."
    ;;
remove)
    rm -f "$conf/ecam-lockscreen.conf"
    kpackagetool6 -t Plasma/Shell -r "$id"
    echo "Plasma's own lock screen is back after logging out and in again."
    ;;
*)
    echo "usage: $0 install PACKAGE | remove" >&2
    exit 2
    ;;
esac
systemctl --user daemon-reload
