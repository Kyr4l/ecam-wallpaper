# ECAM wallpaper

An Airbus-style ECAM for the KDE Plasma 6 desktop and for Android. It shows the
real state of the machine and reports cautions and warnings.

Not affiliated with Airbus, and not for use in an aircraft.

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

## Develop

    cargo test
    cd plasma/lockscreen/tests && QT_QPA_PLATFORM=offscreen qmltestrunner6 -import mocks
    cargo run --release --example dump -- caution > caution.svg
    cargo run --release --example dump -- bench 40

The font is B612 Mono, under the SIL Open Font License.
# ecam-wallpaper
