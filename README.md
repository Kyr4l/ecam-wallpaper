# ECAM wallpaper

An Airbus-style ECAM for the KDE Plasma 6 desktop and for Android. It shows the
real state of the machine and reports cautions and warnings.

Not affiliated with Airbus, and not for use in an aircraft.

![The desktop: engines and messages on the left, the system overview on the right](docs/screenshots/desktop.png)

The left display shows the engines (CPU and GPUs), power, memory and battery, with
warnings and cautions below them, and memos beside those. The right display shows an
overview of the system, or one page of it.

| A caution | A warning |
| --- | --- |
| ![The battery is low and a service has failed: cautions with what to do](docs/screenshots/caution.png) | ![A warning in red](docs/screenshots/warning.png) |
| **The electrical page** | **The CPU page** |
| ![Battery, external power and the main bus](docs/screenshots/electrical.png) | ![Load, temperature and clock of every core](docs/screenshots/cpu.png) |
| **The login screen** (the lock screen looks the same) | **The splash screen** |
| ![A large clock, the gauges, and the login](docs/screenshots/login.png) | ![SELF TEST IN PROGRESS, with a status line below](docs/screenshots/splash.png) |

![The ECAM Glareshield Plasma theme with Dolphin](docs/screenshots/theme.png)

The screenshots of the desktop show ECAM's demo readings.

## Install on Plasma

Needs Rust, CMake, Ninja, a C++20 compiler and Qt 6.7+ with its Quick headers.
On openSUSE: `sudo zypper install qt6-quick-devel`.

    cmake -S . -B build -G Ninja
    cmake --build build --target install-user

This installs or upgrades the wallpaper for the current user, without root.
Then right-click the desktop, choose *Desktop and Wallpaper*, and pick *ECAM*.

To remove it: `kpackagetool6 -t Plasma/Wallpaper -r io.github.kyr4l.ecam`.

The plugin is compiled against the installed Qt, so rebuild after a Qt upgrade
if the wallpaper stops loading.

### Several monitors

Choose ECAM for each screen that should show it. By default the displays spread
over these screens: the main one shows the gauges and messages, the next one the
system overview, and further ones a page each (CPU, storage, system, electrical),
from left to right. A screen that is alone shows both displays. *Show* on the
*Layout* tab sets a screen by hand, and the desktop's right-click menu its page.

All screens have the same settings, apart from the *Layout* tab, the page and
its turning. Whatever is applied on one reaches the others, also a screen that was
unplugged or gets its first ECAM later. *Same settings on all screens* turns that
off for a screen, which then has its own alert limits, too.

The machine is read once for all screens. A new alert turns the page on one
screen only, and a screen is drawn again only if its own picture has changed.

### Settings

*Configure Desktop and Wallpaper* has over 80 settings on six tabs, with a live
preview: placement and size, what each gauge, bar and line shows, colours, a
picture behind the displays, alert limits, and how often to read. The names are
in `plasma/package/contents/config/main.xml`; a test keeps that file, the
settings page and `crates/ecam-core/src/config.rs` in step.

Every Intel, AMD and NVIDIA GPU is found by itself, discrete cards first. Cards
that are powered down are never woken to be read. NVIDIA's load, temperature and
clock need the driver's library (about 22 MB), so they are a setting, and are only
read where the driver keeps the card powered anyway. Intel's load is the share
of time the GPU was awake; exact figures would need root.

Nothing on the desktop has a fixed place: the displays take the shape of the
screen, and the sections flow into as many columns as fit. By default everything
is as large as it can be while all of it has room; *Size of their components*
changes that, and the layout follows. The system display shows an overview or one
full page; the desktop's right-click menu switches between them.

Sizes and network speeds use the units that Plasma is set to (*Region & Language*,
*Binary units*): IEC, JEDEC or metric. The *Behaviour* tab can choose others. IEC
units are shortened to KI, MI and GI.

Fan speeds come from the kernel. Where [pavfan](https://github.com/Kyr4l/pavfan)
runs, its set speed is shown instead, since HP's driver always reports 0 on that
laptop. A fan that never told a speed shows `--` and raises no alert.

Unread messages and mail are counted from Plasma's notifications, by what each
notification or its app's desktop file declares. Their text is never read.

### Lock screen

ECAM can also be the lock screen: a large clock, and a login with your picture,
the password, keys for sleep, hibernate, switch user, restart and shut down, and
what is playing with keys for it. Plasma's own *Show clock* and *Media controls*
settings for the lock screen count here, too.

    cmake --build build --target install-lockscreen

Log out and in again, then choose *ECAM* in *System Settings*, *Screen Locking*,
*Configure Appearance*. Its *Lock screen* tab has three ways to open the login:
the clock glides up, only a clock at first, or a hard page change. The other tabs
are those of the desktop, but with settings of their own.

Plasma's own program still checks the password; only its looks are replaced. If
these fail to load, it shows its built-in screen. `remove-lockscreen` undoes the
installation, and nothing outside your home folder is touched. KWin is told
which lock screen to use in `~/.config/systemd/user/plasma-kwin_wayland.service.d`.
Programs started by a global shortcut inherit that, so restart the desktop with
`systemctl --user restart plasma-plasmashell`, not by typing `plasmashell`.

### Login screen (SDDM)

The login screen after booting can look and move like the lock screen. It adds a
list of users, a field for other names, and the session where there are several.
This makes an archive of it, `build/ecam-sddm.tar.gz`:

    cmake --build build --target sddm-theme

In *System Settings*, *Colors & Themes*, *Login Screen (SDDM)*, choose *Install From
File...*, pick the archive, then select *ECAM* and apply. To go back, select another theme there.
To see it without logging out:
`sddm-greeter-qt6 --test-mode --theme /usr/share/sddm/themes/ecam`. Close that with
Alt+F4; nobody is logged in by it, and it has no power keys.

Its settings are listed in `plasma/sddm/theme.conf`, and those of the lock screen
have the same names. Put your own into `plasma/sddm/theme.conf.user`, below a line
`[General]`, then make and install the archive again. Git ignores that file, but
the archive contains it. A picture must be one that every user can read.

Without ECAM's plugin, for example after a Qt upgrade, the login still works, but
shows no gauges. `Gauges=false` turns them off.

If the login screen itself should ever fail, choose another theme on a text console
(Ctrl+Alt+F3), and restart it:

    sudo sed -i 's/^Current=ecam$/Current=breeze/' /etc/sddm.conf.d/kde_settings.conf
    sudo systemctl restart display-manager

### Splash screen

Between the login and the desktop, every monitor can show the self test of an Airbus
display. There are three to choose from:

- *ECAM*: below it a status line as on the lower display, with a chronometer since
  the login, the time, and what is still starting.
- *ECAM start memo*: a memo of what has started, as the take-off memo: cyan is
  still to come, green is done.
- *ECAM self test*: the self test and nothing else; nothing on it moves.

    cmake --build build --target install-splash

Then choose one in *System Settings*, *Colors & Themes*, *Splash Screen*. To see one at
once, for a few seconds: `ksplashqml --test io.github.kyr4l.ecam.splash` (or
`.splash.memo`, `.splash.plain`).

Plasma tells a splash screen only how many parts have started, not which, and most of
them start at once; the desktop, which takes longest, ends it. So there is no
progress bar. The 40 seconds are real: Plasma's systemd service ends any splash
screen after that time. To remove them, choose another one there, then
`kpackagetool6 -t Plasma/LookAndFeel -r` with each of the three names.

### Plasma theme

*ECAM Glareshield* dresses the rest of Plasma to go with the wallpaper: the slate grey
around ECAM's displays, framed keys whose strip lights up cyan for the active
window and amber for one that wants attention, and ECAM's colours for text and
focus.

    cmake --build build --target install-theme

Then choose *ECAM Glareshield* in *System Settings*, *Colors & Themes*, *Global Theme*.
It sets the colours, the Plasma style, the window borders and the splash screen,
and keeps Breeze's icons and application style. It leaves the wallpaper and the
desktop's layout alone. For the font of the displays, choose *B612* in *Text &
Fonts*; it comes with the theme. Everything goes into your home folder.

GTK apps follow the colours as well. Those made with libadwaita, which draw their own
title bar, get them and the framed window keys from `~/.config/gtk-4.0/ecam.css`.
The colours are those of whatever scheme Plasma is set to; restart an app to see a
change. Firefox draws its own buttons too: for the keys there, right-click its
toolbar, choose *Customize Toolbar*, and tick *Title Bar*.

Flatpak apps cannot read that folder until you let them, here Shortwave:

    flatpak override --user --filesystem=xdg-config/gtk-3.0:ro --filesystem=xdg-config/gtk-4.0:ro de.haeckerfelix.Shortwave

Without a name at the end it applies to all your Flatpak apps. GTK 3 apps from Flatpak
also need the Breeze theme there: `flatpak install flathub org.gtk.Gtk3theme.Breeze`.

To remove it all, choose another global theme and window decoration first. Then delete
*ECAM Glareshield* on the pages *Global Theme*, *Colors* and *Plasma Style* of *System
Settings*, wherever it is still listed, and B612 in the font manager. The settings have
no way to remove window borders and the GTK file:

    rm -r ~/.local/share/aurorae/themes/ECAM-Glareshield
    sed -i '/ecam\.css/d' ~/.config/gtk-4.0/gtk.css
    rm ~/.config/gtk-4.0/ecam.css

And to take back the permission of a Flatpak app, here Shortwave, with any others you
gave it yourself: `flatpak override --user --reset de.haeckerfelix.Shortwave`.

The *ECAM* splash screens show up under *Global Theme*, too, as Plasma lists every
splash screen there. Choose them under *Splash Screen* instead.

The theme's files are made by `plasma/theme/make.py` from one table of colours.

## Install on Android

Needs Android 11 or later on a 64-bit ARM phone. To build: the Android SDK
(platform 36.1, build tools, NDK), a JDK, `zip`, and Rust's
`aarch64-linux-android` target. Gradle is not used.

    ./android/build.sh
    adb install -r build/android/ecam.apk

Then open the ECAM app and tap *Set as wallpaper*. The APK is signed with the
local debug key, which is fine for your own phone but not for publishing.

The app's settings change the display's height, position, gauges, colours and
alert limits, with a live preview. Unread counts need notification access, which
the *Memos* tab asks for. ECAM recognises calls, mails and chats by what each
notification declares, not by a list of apps. It keeps only counts, and has no
internet permission.

Android hides overall CPU load, CPU temperature and other apps' faults from
ordinary apps, so the phone shows thermal headroom, CPU clock, battery, memory,
storage and network instead.

## Layout

- `crates/ecam-core`: data model, alert rules and drawing. No platform code.
- `crates/ecam-linux`: sysfs/procfs sampler, background thread, C interface.
- `crates/ecam-android`: JNI interface of the core.
- `android`: the live wallpaper service, settings screen and build script.
- `plasma/plugin`: Qt Quick item that draws the core's output; D-Bus listeners.
- `plasma/package`: the Plasma wallpaper and its settings page.
- `plasma/lockscreen`: the looks of the lock screen, its setup and its tests.
- `plasma/sddm`: the login screen, which shares files with the lock screen.
- `plasma/splash`: the three splash screens, which share files with the lock screen, too.
- `plasma/theme`: the Glareshield global theme, its Plasma style, window borders, colours and fonts.

## Develop

    cargo test
    cd plasma/lockscreen/tests && QT_QPA_PLATFORM=offscreen qmltestrunner6 -import mocks
    cd plasma/sddm/tests && QT_QPA_PLATFORM=offscreen qmltestrunner6  # tests build/sddm
    cd plasma/splash/tests && QT_QPA_PLATFORM=offscreen qmltestrunner6  # tests build/splash
    cargo run --release --example dump -- caution > caution.svg
    cargo run --release --example dump -- bench 40

The fonts are B612 and B612 Mono, under the SIL Open Font License.
# ecam-wallpaper
