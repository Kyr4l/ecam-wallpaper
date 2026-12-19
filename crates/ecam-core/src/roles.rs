//! Who shows what when several screens have an ECAM. As in a cockpit, the
//! engine display and the system display each get a screen of their own.

use crate::config::Config;

/// `Config::displays`: the screens share the displays out among themselves.
pub const SPREAD: i32 = 3;

/// The pages of further system displays. An overview is already there, and a
/// computer without a battery has little to say about ELEC.
const FURTHER: [i32; 4] = [3, 4, 1, 2];

/// What one screen shows, in terms of the settings with the same names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Role {
    pub displays: i32,
    pub page: i32,
    /// Whether alerts may call up their page here.
    pub alert_pages: bool,
    /// The page follows from the place of the screen, not from its setting.
    pub given: bool,
}

impl Role {
    /// The role of a screen that is alone.
    pub fn alone(c: &Config) -> Self {
        let displays = if (0..SPREAD).contains(&c.displays) { c.displays } else { 0 };
        Self { displays, page: c.page, alert_pages: c.alert_pages, given: false }
    }

    pub fn apply(self, c: &Config) -> Config {
        Config { displays: self.displays, page: self.page, alert_pages: self.alert_pages, ..c.clone() }
    }
}

/// The role of each screen. They come in their order, the main one first, with
/// their settings and whether they are being watched at all.
pub fn roles(screens: &[(&Config, bool)]) -> Vec<Role> {
    let mut out: Vec<Role> = screens.iter().map(|(c, _)| Role::alone(c)).collect();
    if screens.len() > 1 {
        let mut engines = screens.iter().any(|(c, _)| matches!(c.displays, 0 | 1));
        let mut pages = 0;
        for (role, (c, _)) in out.iter_mut().zip(screens) {
            if c.displays == SPREAD {
                role.displays = if engines { 2 } else { 1 };
                engines = true;
            }
            if role.displays == 2 {
                if c.displays == SPREAD && c.page == 0 && pages > 0 {
                    (role.page, role.given) = (FURTHER[(pages - 1) % FURTHER.len()], true);
                }
                pages += 1;
            }
        }
    }
    // One screen is enough to show what an alert is about; the others keep
    // their pages. It should be one that can be seen.
    let able = |i: &usize| out[*i].displays != 1 && out[*i].alert_pages;
    let first = (0..out.len()).filter(able).min_by_key(|&i| !screens[i].1);
    for (i, role) in out.iter_mut().enumerate() {
        role.alert_pages = Some(i) == first;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(displays: i32, page: i32) -> Config {
        Config { displays, page, ..Config::default() }
    }

    /// Displays and page of each screen.
    fn shown(configs: &[Config]) -> Vec<(i32, i32)> {
        roles(&configs.iter().map(|c| (c, true)).collect::<Vec<_>>()).into_iter().map(|r| (r.displays, r.page)).collect()
    }

    #[test]
    fn displays_spread_over_the_screens() {
        assert_eq!(shown(&[with(SPREAD, 2)]), [(0, 2)]);
        assert_eq!(shown(&vec![with(SPREAD, 0); 2]), [(1, 0), (2, 0)]);
        assert_eq!(shown(&vec![with(SPREAD, 0); 3]), [(1, 0), (2, 0), (2, 3)]);
        // However many there are, no two neighbours show the same.
        let many = shown(&vec![with(SPREAD, 0); 9]);
        assert!(many.windows(2).all(|w| w[0] != w[1]));
    }

    #[test]
    fn choices_by_hand_are_kept() {
        assert_eq!(shown(&[with(0, 1), with(0, 0), with(2, 4)]), [(0, 1), (0, 0), (2, 4)]);
        // The engines are on the second screen, so the first takes the pages.
        assert_eq!(shown(&[with(SPREAD, 0), with(1, 0), with(SPREAD, 0)]), [(2, 0), (1, 0), (2, 3)]);
        // A page chosen on one screen changes nothing on the others.
        assert_eq!(shown(&[with(SPREAD, 0), with(SPREAD, 4), with(SPREAD, 0)]), [(1, 0), (2, 4), (2, 3)]);
        assert_eq!(shown(&[with(SPREAD, 0), with(SPREAD, 0), with(2, 0)]), [(1, 0), (2, 0), (2, 0)]);
        assert_eq!(shown(&[with(2, 0), with(SPREAD, 0)]), [(2, 0), (1, 0)]);
    }

    #[test]
    fn an_alert_turns_the_page_of_one_visible_screen() {
        let c = with(SPREAD, 0);
        let turns = |watched: [bool; 3]| roles(&watched.map(|w| (&c, w))).into_iter().map(|r| r.alert_pages).collect::<Vec<_>>();
        assert_eq!(turns([true, true, true]), [false, true, false]);
        assert_eq!(turns([true, false, true]), [false, false, true]);
        assert_eq!(turns([false, false, false]), [false, true, false]);
        let never = Config { alert_pages: false, ..c.clone() };
        assert_eq!(roles(&[(&never, true), (&never, true)]).iter().filter(|r| r.alert_pages).count(), 0);
    }
}
