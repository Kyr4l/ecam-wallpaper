//! Settings of the desktop version. The front end sends `Key=value` lines with
//! the names used in `plasma/package/contents/config/main.xml`.

use crate::palette::Rgba;

trait Value: Sized {
    fn parse(s: &str) -> Option<Self>;
}

impl Value for bool {
    fn parse(s: &str) -> Option<Self> {
        s.parse().ok()
    }
}

impl Value for i32 {
    fn parse(s: &str) -> Option<Self> {
        s.parse().ok()
    }
}

impl Value for String {
    fn parse(s: &str) -> Option<Self> {
        Some(s.to_owned())
    }
}

/// `#rrggbb`, or `#aarrggbb` with the alpha ignored.
impl Value for Rgba {
    fn parse(s: &str) -> Option<Self> {
        let hex = s.strip_prefix('#')?;
        let v = u32::from_str_radix(hex, 16).ok().filter(|_| matches!(hex.len(), 6 | 8))?;
        let [_, r, g, b] = v.to_be_bytes();
        Some([r, g, b, 255])
    }
}

macro_rules! config {
    ($($(#[$doc:meta])* $key:ident $field:ident: $ty:ty = $default:expr;)*) => {
        #[derive(Clone, Debug, PartialEq)]
        pub struct Config {
            $($(#[$doc])* pub $field: $ty,)*
        }

        impl Default for Config {
            fn default() -> Self {
                Self { $($field: $default,)* }
            }
        }

        impl Config {
            pub const KEYS: &[&str] = &[$(stringify!($key)),*];

            /// Unknown keys and unreadable values are ignored.
            fn set(&mut self, key: &str, value: &str) {
                match key {
                    $(stringify!($key) => if let Some(v) = Value::parse(value) { self.$field = v },)*
                    _ => {}
                }
            }
        }
    };
}

config! {
    // ---- several screens, handled by the front end
    /// All screens with this setting have the same settings, apart from those
    /// about the layout and the page.
    SharedSettings shared_settings: bool = true;
    /// When the shared settings were changed, in ms since 1970; the latest win.
    /// Text, as Plasma reads no numbers of this size.
    SharedRevision shared_revision: String = String::new();

    // ---- layout
    /// 0 both, 1 engines and messages only, 2 system pages only, 3 spread over
    /// the screens: both if there is one, else a display on each.
    Displays displays: i32 = 3;
    /// 0 whichever leaves more room, 1 side by side, 2 stacked.
    Arrangement arrangement: i32 = 0;
    SwapDisplays swap: bool = false;
    Size size: i32 = 100;
    /// Percent of the largest size at which everything has room. The layout follows.
    ComponentSize component_size: i32 = 100;
    PositionX position_x: i32 = 50;
    PositionY position_y: i32 = 50;
    Gap gap: i32 = 24;
    /// Pixels from the edge of the screen to the first thing drawn.
    MarginTop margin_top: i32 = 28;
    BottomMargin margin_bottom: i32 = 64;
    MarginLeft margin_left: i32 = 28;
    MarginRight margin_right: i32 = 28;

    // ---- engines, resources and memos
    /// 0 nothing, 1 CPU, 2 to 4 the first to third GPU, 5 to 8 a fan. Discrete GPUs come first.
    Engine1 engine1: i32 = 1;
    Engine2 engine2: i32 = 2;
    /// What does not exist is left out.
    Engine3 engine3: i32 = 3;
    Engine4 engine4: i32 = 0;
    Engine5 engine5: i32 = 0;
    ShowFans show_fans: bool = true;
    ShowClocks show_clocks: bool = true;
    ShowProfile show_profile: bool = true;
    /// 0 nothing, 1 memory, 2 swap, 3 battery, 4 first disk, 5 second disk, 6 CPU, 7 first GPU, 8 second GPU, 9 zram.
    Resource1 resource1: i32 = 1;
    Resource2 resource2: i32 = 2;
    Resource3 resource3: i32 = 3;
    ShowActions show_actions: bool = true;
    MemoPower memo_power: bool = true;
    MemoGpu memo_gpu: bool = true;
    MemoNetwork memo_network: bool = true;
    MemoVpn memo_vpn: bool = true;
    MemoBluetooth memo_bluetooth: bool = true;
    MemoMessages memo_messages: bool = true;
    MemoMail memo_mail: bool = true;
    MemoOther memo_other: bool = false;
    MemoQuiet memo_quiet: bool = true;

    // ---- system pages
    /// 0 an overview of everything, 1 system, 2 electrical, 3 CPU, 4 storage.
    Page page: i32 = 0;
    AlertPages alert_pages: bool = true;
    /// Seconds per page, 0 to stay on one.
    CyclePages cycle_pages: i32 = 0;
    ShowStatusBar show_status: bool = true;
    /// 0 nothing, 1 NVMe, 2 CPU, 3 chipset temperature, 4 clock, 5 date, 6 uptime, 7 battery, 8 GPU temperature.
    Status1 status1: i32 = 1;
    Status2 status2: i32 = 4;
    Status3 status3: i32 = 6;
    Clock12h clock_12h: bool = false;
    ClockSeconds clock_seconds: bool = false;
    /// 0 as Plasma is set up, 1 IEC, 2 JEDEC, 3 metric; see `sizes`.
    Units units: i32 = 0;
    /// Names as shown, separated by commas.
    HiddenDisks hidden_disks: String = String::new();

    // ---- look
    /// 0 ECAM, 1 CRT, 2 ICE, 3 NIGHT, 4 the colours below.
    Theme theme: i32 = 0;
    /// 0 all black, 1 ECAM grey around the displays, 2 the colours below.
    Background background: i32 = 0;
    ColorText color_text: Rgba = [0xf1, 0xf4, 0xf5, 255];
    ColorLines color_lines: Rgba = [0xc9, 0xd1, 0xd6, 255];
    ColorNormal color_normal: Rgba = [0x2f, 0xe3, 0x5b, 255];
    ColorUnits color_units: Rgba = [0x3f, 0xd8, 0xf5, 255];
    ColorCaution color_caution: Rgba = [0xff, 0x9d, 0x26, 255];
    ColorWarning color_warning: Rgba = [0xff, 0x41, 0x36, 255];
    ColorBackground color_background: Rgba = [0x12, 0x18, 0x1c, 255];
    ColorPanel color_panel: Rgba = [0x02, 0x04, 0x05, 255];
    Brightness brightness: i32 = 100;
    LineWidth line_width: i32 = 100;
    PanelOpacity panel_opacity: i32 = 100;
    PanelBorder panel_border: bool = false;
    /// Drawn by the front end; here it only means "leave the background out".
    BackgroundImage background_image: String = String::new();
    ShiftPixels shift_pixels: bool = false;
    NightDim night_dim: bool = false;
    NightFrom night_from: i32 = 22;
    NightTo night_to: i32 = 7;
    NightBrightness night_brightness: i32 = 60;

    // ---- alerts
    AlertCpu alert_cpu: bool = true;
    AlertGpu alert_gpu: bool = true;
    AlertFans alert_fans: bool = true;
    AlertBattery alert_battery: bool = true;
    AlertMemory alert_memory: bool = true;
    AlertStorage alert_storage: bool = true;
    AlertServices alert_services: bool = true;
    AlertVpn alert_vpn: bool = true;
    AlertNetwork alert_network: bool = false;
    /// Degrees below the CPU's own limit.
    CpuMargin cpu_margin: i32 = 5;
    GpuHot gpu_hot: i32 = 90;
    NvmeHot nvme_hot: i32 = 80;
    BatteryLow battery_low: i32 = 15;
    BatteryCritical battery_critical: i32 = 5;
    MemoryHigh memory_high: i32 = 90;
    StallHigh stall_high: i32 = 10;
    StorageHigh storage_high: i32 = 90;
    /// Unit names separated by commas; `*` at the end matches any rest.
    IgnoredUnits ignored_units: String = String::new();
    /// Keep cautions off the list while Do Not Disturb is on.
    QuietCautions quiet: bool = true;

    // ---- behaviour
    Refresh refresh: i32 = 2;
    /// On battery; 0 for the same as above.
    RefreshBattery refresh_battery: i32 = 0;
    PauseWhenCovered pause_when_covered: bool = true;
    GpuReadings gpu_readings: bool = false;
    /// 0 the real system, 1 to 3 the demos.
    Demo demo: i32 = 0;

    // ---- lock screen, handled by the front end
    /// 0 the clock glides up, 1 only a clock at first, 2 a hard page change.
    LockStyle lock_style: i32 = 0;
    /// Milliseconds that the clock moves.
    LockSpeed lock_speed: i32 = 450;
}

impl Config {
    pub fn parse(text: &str) -> Self {
        let mut c = Self::default();
        for (key, value) in text.lines().filter_map(|l| l.split_once('=')) {
            c.set(key, value);
        }
        c
    }

    /// How many of a unit make the next one, and what KiB, MiB and GiB are
    /// called. IEC has names of its own for steps of 1024; JEDEC counts the same
    /// but says KB, MB and GB, which in metric are steps of 1000.
    pub(crate) fn sizes(&self) -> (f32, [&'static str; 3]) {
        match self.units {
            2 => (1024.0, ["KB", "MB", "GB"]),
            3 => (1000.0, ["KB", "MB", "GB"]),
            _ => (1024.0, ["KI", "MI", "GI"]),
        }
    }

    pub fn hides_disk(&self, name: &str) -> bool {
        list(&self.hidden_disks).any(|d| d.eq_ignore_ascii_case(name))
    }

    pub fn ignores_unit(&self, name: &str) -> bool {
        list(&self.ignored_units).any(|u| match u.strip_suffix('*') {
            Some(start) => name.starts_with(start),
            None => name == u || name.strip_suffix(".service") == Some(u),
        })
    }

    pub(crate) fn is_night(&self, hour: u8) -> bool {
        let (h, from, to) = (i32::from(hour), self.night_from, self.night_to);
        self.night_dim && if from <= to { (from..to).contains(&h) } else { h >= from || h < to }
    }
}

fn list(s: &str) -> impl Iterator<Item = &str> {
    s.split(',').map(str::trim).filter(|s| !s.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    const XML: &str = include_str!("../../../plasma/package/contents/config/main.xml");
    const FORM: &str = include_str!("../../../plasma/package/contents/ui/config.qml");

    /// Names and defaults live in two files; they must say the same.
    #[test]
    fn matches_the_settings_file() {
        let mut text = String::new();
        let mut names = vec![];
        for entry in XML.split("<entry ").skip(1) {
            let name = entry.split("name=\"").nth(1).unwrap().split('"').next().unwrap();
            let value = entry.split("<default>").nth(1).map_or("", |d| d.split('<').next().unwrap());
            text += &format!("{name}={value}\n");
            names.push(name);
            assert!(FORM.contains(&format!("cfg_{name}")), "{name} is missing from the settings page");
        }
        assert_eq!(names, Config::KEYS);
        // Start from different values, so that a default that fails to parse shows.
        let mut c = Config { size: 1, gap: 1, theme: 9, alert_cpu: false, color_text: [0; 4], ..Config::default() };
        for (k, v) in text.lines().filter_map(|l| l.split_once('=')) {
            c.set(k, v);
        }
        assert_eq!(c, Config::default());
    }

    #[test]
    fn reads_values_and_survives_nonsense() {
        let c = Config::parse("Size=70\nColorText=#ff102030\nSwapDisplays=true\nGap=wide\nColorLines=#xyz\nNope=1\nrubbish");
        assert_eq!((c.size, c.color_text, c.swap, c.gap), (70, [0x10, 0x20, 0x30, 255], true, 24));
        assert_eq!(c.color_lines, Config::default().color_lines);
    }

    #[test]
    fn lists_match_names() {
        let c = Config::parse("HiddenDisks= root , DATA\nIgnoredUnits=cups, snap*");
        assert!(c.hides_disk("ROOT") && c.hides_disk("DATA") && !c.hides_disk("DAT"));
        assert!(c.ignores_unit("cups.service") && c.ignores_unit("snapd.socket") && !c.ignores_unit("cupsd.service"));
        assert!(!Config::default().ignores_unit("") && !Config::default().hides_disk(""));
    }

    #[test]
    fn night_may_pass_midnight() {
        let c = |from, to| Config { night_dim: true, night_from: from, night_to: to, ..Config::default() };
        assert!(c(22, 7).is_night(23) && c(22, 7).is_night(6) && !c(22, 7).is_night(7));
        assert!(c(1, 5).is_night(1) && !c(1, 5).is_night(5) && !Config::default().is_night(23));
    }
}
