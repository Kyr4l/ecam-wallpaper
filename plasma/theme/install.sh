#!/bin/sh
# install.sh: puts the Glareshield theme into your home folder. Nothing needs root,
# and nothing is deleted. Then choose it in System Settings, Global Theme.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
data=${XDG_DATA_HOME:-$HOME/.local/share}
gtk=${XDG_CONFIG_HOME:-$HOME/.config}/gtk-4.0
package() {
    kpackagetool6 -t "$1" -u "$2" >/dev/null 2>&1 || kpackagetool6 -t "$1" -i "$2"
}
package Plasma/Theme "$here/style"
package Plasma/LookAndFeel "$here/global"
install -D -m 644 "$here/colors/ECAMGlareshield.colors" "$data/color-schemes/ECAMGlareshield.colors"
install -d "$data/aurorae/themes/ECAM-Glareshield" "$data/fonts/B612"
install -m 644 "$here"/decoration/* "$data/aurorae/themes/ECAM-Glareshield/"
install -m 644 "$here"/fonts/* "$data/fonts/B612/"
fc-cache "$data/fonts" || true
# GTK apps made with libadwaita take colours only from here. Plasma keeps lines
# added to its gtk.css. The import of colors.css must be there, and come first.
install -D -m 644 "$here/gtk-4.0/ecam.css" "$gtk/ecam.css"
for name in colors.css ecam.css; do
    grep -qsF "@import '$name';" "$gtk/gtk.css" || printf "\n@import '%s';\n" "$name" >> "$gtk/gtk.css"
done
echo "Now choose ECAM Glareshield in System Settings, Colors & Themes, Global Theme."
echo "For the font of the displays, choose B612 in System Settings, Text & Fonts."
echo "Flatpak apps need permission to read GTK's colours; the README says how."
