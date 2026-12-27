//! What Peeroxide's tray icon shows and offers (UC-12, UC-13): the menu, the tooltip, the red
//! dot while broadcasting, and what closing the main window does. The icon itself is
//! `peeroxide_tray`'s.

use std::collections::BTreeMap;
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use eframe::egui;
use peeroxide_audio::{AudioApp, MutedApps};
use peeroxide_tray::{Event, Icon, Item};

use crate::app_list::AppList;
use crate::{mute_apps, volume};

/// Names come from other people, and window titles can be long.
const MAX_NAME: usize = 40;
/// How long opening the menu may wait for a fresh list of the apps playing sound.
const APPS_WITHIN: Duration = Duration::from_millis(300);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    Open,
    StopBroadcast,
    MuteApp {
        key: String,
        muted: bool,
    },
    Volume(u16),
    Muted(bool),
    StopWatching,
    /// Install the new version, or restart into it.
    Update,
    Quit,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sharing {
    pub source: String,
    pub viewers: usize,
    /// A monitor's sound is shared, so apps can be left out of it.
    pub mute_apps: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Watching {
    pub name: String,
    pub audio: bool,
}

/// What is going on, as far as the tray cares. The app keeps it up to date.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Status {
    pub sharing: Option<Sharing>,
    pub watching: Option<Watching>,
    /// In percent, like the most it can be set to.
    pub volume: u16,
    pub volume_limit: u16,
    pub muted: bool,
    /// Remembered mute choices, by executable name.
    pub audio_apps: BTreeMap<String, bool>,
    /// What the update button says, and whether it can be clicked.
    pub update: Option<(String, bool)>,
}

/// What closing the main window does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Close {
    /// Hide it; everything goes on.
    ToTray,
    Quit,
}

/// The window is only hidden while an icon can bring it back (NFR-17).
pub fn on_close(quitting: bool, icon_shown: bool) -> Close {
    if icon_shown && !quitting {
        Close::ToTray
    } else {
        Close::Quit
    }
}

/// Fit for a menu or a notification: one short line, without characters that hide or reorder
/// text (AC-16).
pub fn clean(name: &str) -> String {
    let invisible = |c: char| {
        c.is_control()
            || matches!(c,
                '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}'
                | '\u{061c}' | '\u{feff}')
    };
    let visible: String = name
        .chars()
        .map(|c| if c.is_whitespace() { ' ' } else { c })
        .filter(|c| !invisible(*c))
        .collect();
    let visible = visible.trim();
    if visible.chars().count() <= MAX_NAME {
        return visible.to_owned();
    }
    let mut cut: String = visible.chars().take(MAX_NAME - 1).collect();
    cut.push('…');
    cut
}

fn viewers(n: usize) -> String {
    format!("{n} viewer{}", if n == 1 { "" } else { "s" })
}

pub fn tooltip(status: &Status) -> String {
    let mut text = String::from("Peeroxide");
    if let Some(s) = &status.sharing {
        text.push_str(&format!("\nSharing your screen · {}", viewers(s.viewers)));
    }
    if let Some(w) = &status.watching {
        text.push_str(&format!("\nWatching {}", clean(&w.name)));
    }
    text
}

/// The level to tick: the one offered that is in use, if any.
fn volume_items(volume: u16, muted: bool, limit: u16) -> Vec<Item<Action>> {
    let mut items = vec![
        Item::check("Mute", Action::Muted(!muted), muted),
        Item::Separator,
    ];
    items.extend(
        volume::levels(limit)
            .into_iter()
            .map(|v| Item::check(format!("{v}%"), Action::Volume(v), !muted && v == volume)),
    );
    items
}

fn mute_items(status: &Status, apps: &[AudioApp], muted: &MutedApps) -> Vec<Item<Action>> {
    let rows = mute_apps::rows(apps, muted, &status.audio_apps);
    if rows.is_empty() {
        return vec![Item::Label("No app is playing sound right now".into())];
    }
    rows.into_iter()
        .map(|row| {
            let name = clean(&row.name);
            let text = if row.absent {
                format!("{name} (not running)")
            } else {
                name
            };
            let action = Action::MuteApp {
                key: row.key,
                muted: !row.muted,
            };
            Item::check(text, action, row.muted)
        })
        .collect()
}

pub fn menu(status: &Status, apps: &[AudioApp], muted: &MutedApps) -> Vec<Item<Action>> {
    let mut items = vec![
        Item::Action {
            text: "Open Peeroxide".into(),
            action: Action::Open,
            checked: false,
            default: true,
        },
        Item::Separator,
    ];
    if let Some(s) = &status.sharing {
        items.push(Item::Label(format!(
            "Sharing {} · {}",
            clean(&s.source),
            viewers(s.viewers)
        )));
        if s.mute_apps {
            items.push(Item::Submenu {
                text: "Mute apps".into(),
                items: mute_items(status, apps, muted),
            });
        }
        items.push(Item::action("Stop broadcasting", Action::StopBroadcast));
        items.push(Item::Separator);
    }
    if let Some(w) = &status.watching {
        items.push(Item::Label(format!("Watching {}", clean(&w.name))));
        if w.audio {
            items.push(Item::Submenu {
                text: "Volume".into(),
                items: volume_items(status.volume, status.muted, status.volume_limit),
            });
        }
        items.push(Item::action("Stop watching", Action::StopWatching));
        items.push(Item::Separator);
    }
    match &status.update {
        Some((text, true)) => items.push(Item::action(text, Action::Update)),
        Some((text, false)) => items.push(Item::Label(text.clone())),
        None => {}
    }
    items.push(Item::action("Quit Peeroxide", Action::Quit));
    items
}

/// The app's picture at `size`, with a red dot in the corner while broadcasting (AC-15).
fn draw(picture: &egui::IconData, size: u32, live: bool) -> Icon {
    let (w, h) = (picture.width as usize, picture.height as usize);
    let n = size as usize;
    let mut rgba = Vec::with_capacity(n * n * 4);
    for y in 0..n {
        for x in 0..n {
            // The average of the pixels this one covers, weighted by how opaque they are.
            let (x0, x1) = (x * w / n, ((x + 1) * w).div_ceil(n));
            let (y0, y1) = (y * h / n, ((y + 1) * h).div_ceil(n));
            let mut sum = [0u64; 4];
            for sy in y0..y1 {
                for sx in x0..x1 {
                    let i = (sy * w + sx) * 4;
                    let p = &picture.rgba[i..i + 4];
                    let a = u64::from(p[3]);
                    for c in 0..3 {
                        sum[c] += u64::from(p[c]) * a;
                    }
                    sum[3] += a;
                }
            }
            let count = ((x1 - x0) * (y1 - y0)) as u64;
            let color = |c: usize| (sum[c].checked_div(sum[3]).unwrap_or(0)) as u8;
            rgba.extend([color(0), color(1), color(2), (sum[3] / count) as u8]);
        }
    }
    if live {
        let side = size as f32;
        let (radius, ring) = (side * 0.27, side * 0.07);
        let center = side - radius;
        for (i, p) in rgba.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let (x, y) = ((i % n) as f32 + 0.5, (i / n) as f32 + 0.5);
            let d = (x - center).hypot(y - center);
            if d <= radius - ring {
                *p = [237, 66, 69, 255];
            } else if d <= radius + ring {
                // Clear of the picture, so the dot stands out on any taskbar.
                *p = [0, 0, 0, 0];
            }
        }
    }
    Icon { size, rgba }
}

/// The icon in the tray, kept in step with a [`Status`]. Dropping it removes the icon.
pub struct AppTray {
    tray: peeroxide_tray::Tray,
    status: Arc<Mutex<Status>>,
    events: Receiver<Event<Action>>,
    picture: egui::IconData,
}

impl AppTray {
    /// `key` tells this profile's copy of the app from the others.
    pub fn start(
        key: &str,
        apps: Arc<AppList>,
        muted: MutedApps,
        ctx: egui::Context,
    ) -> anyhow::Result<Self> {
        let picture =
            eframe::icon_data::from_png_bytes(include_bytes!("../../../assets/icon.png"))?;
        let status = Arc::new(Mutex::new(Status::default()));
        let (tx, events) = channel();
        let tray = peeroxide_tray::Tray::start(
            key,
            draw(&picture, peeroxide_tray::icon_size(), false),
            &tooltip(&Status::default()),
            {
                let status = status.clone();
                move || {
                    let status = status.lock().unwrap().clone();
                    let apps = if status.sharing.as_ref().is_some_and(|s| s.mute_apps) {
                        apps.refreshed(APPS_WITHIN)
                    } else {
                        Vec::new()
                    };
                    menu(&status, &apps, &muted)
                }
            },
            move |event| {
                let _ = tx.send(event);
                ctx.request_repaint_of(egui::ViewportId::ROOT);
            },
        )?;
        Ok(Self {
            tray,
            status,
            events,
            picture,
        })
    }

    pub fn is_shown(&self) -> bool {
        self.tray.is_registered()
    }

    pub fn events(&self) -> Vec<Event<Action>> {
        self.events.try_iter().collect()
    }

    pub fn update(&self, new: Status) {
        let mut status = self.status.lock().unwrap();
        if *status == new {
            return;
        }
        let live = new.sharing.is_some();
        if live != status.sharing.is_some() {
            self.tray
                .set_icon(draw(&self.picture, peeroxide_tray::icon_size(), live));
        }
        let text = tooltip(&new);
        if text != tooltip(&status) {
            self.tray.set_tooltip(&text);
        }
        *status = new;
    }

    /// `text` is ours; names in it go through [`clean`] first.
    pub fn notify(&self, text: &str) {
        tracing::info!(text, "notification");
        self.tray.notify("Peeroxide", text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(items: &[Item<Action>]) -> Vec<String> {
        items
            .iter()
            .map(|i| match i {
                Item::Label(t) => format!("({t})"),
                Item::Action { text, checked, .. } if *checked => format!("✓{text}"),
                Item::Action { text, .. } => text.clone(),
                Item::Submenu { text, items } => format!("{text}: {}", texts(items).join(", ")),
                Item::Separator => "-".into(),
            })
            .collect()
    }

    fn sharing(mute_apps: bool) -> Option<Sharing> {
        Some(Sharing {
            source: "Monitor 1".into(),
            viewers: 1,
            mute_apps,
        })
    }

    fn watching(audio: bool) -> Option<Watching> {
        Some(Watching {
            name: "Ana".into(),
            audio,
        })
    }

    #[test]
    fn with_nothing_running_it_only_opens_and_quits() {
        let items = menu(&Status::default(), &[], &MutedApps::default());
        assert_eq!(texts(&items), ["Open Peeroxide", "-", "Quit Peeroxide"]);
    }

    #[test]
    fn an_update_is_offered_above_quit() {
        let with = |clickable| {
            let status = Status {
                update: Some(("Update to 0.7.0".into(), clickable)),
                ..Default::default()
            };
            texts(&menu(&status, &[], &MutedApps::default()))
        };
        assert_eq!(with(true)[2..], ["Update to 0.7.0", "Quit Peeroxide"]);
        assert_eq!(with(false)[2..], ["(Update to 0.7.0)", "Quit Peeroxide"]);
    }

    #[test]
    fn broadcasting_offers_viewers_mutes_and_stop() {
        let apps = [
            AudioApp {
                key: "discord.exe".into(),
                name: "Discord".into(),
                pids: vec![1],
            },
            AudioApp {
                key: "game.exe".into(),
                name: "Game".into(),
                pids: vec![2],
            },
        ];
        let status = Status {
            sharing: sharing(true),
            ..Default::default()
        };
        let items = menu(&status, &apps, &MutedApps::default());
        assert_eq!(
            texts(&items)[2..],
            [
                "(Sharing Monitor 1 · 1 viewer)",
                "Mute apps: ✓Discord, Game",
                "Stop broadcasting",
                "-",
                "Quit Peeroxide"
            ]
        );
        let Item::Submenu { items: mutes, .. } = &items[3] else {
            panic!("{items:?}")
        };
        let Item::Action { action, .. } = &mutes[0] else {
            panic!("{mutes:?}")
        };
        assert_eq!(
            *action,
            Action::MuteApp {
                key: "discord.exe".into(),
                muted: false
            },
            "picking a muted app unmutes it"
        );

        let window = Status {
            sharing: sharing(false),
            ..Default::default()
        };
        assert!(
            !texts(&menu(&window, &apps, &MutedApps::default()))
                .iter()
                .any(|t| t.starts_with("Mute apps")),
            "a window's sound is one app's"
        );
    }

    #[test]
    fn watching_offers_volume_only_with_sound() {
        let status = Status {
            watching: watching(true),
            volume: 50,
            volume_limit: 100,
            ..Default::default()
        };
        assert_eq!(
            texts(&menu(&status, &[], &MutedApps::default()))[2..5],
            [
                "(Watching Ana)",
                "Volume: Mute, -, 100%, 75%, ✓50%, 25%, 10%",
                "Stop watching"
            ]
        );
        let silent = Status {
            watching: watching(false),
            ..Default::default()
        };
        assert_eq!(
            texts(&menu(&silent, &[], &MutedApps::default()))[2..4],
            ["(Watching Ana)", "Stop watching"]
        );
    }

    #[test]
    fn muted_ticks_mute_and_no_level() {
        let items = texts(&volume_items(50, true, 100));
        assert_eq!(items, ["✓Mute", "-", "100%", "75%", "50%", "25%", "10%"]);
        assert_eq!(
            texts(&volume_items(150, false, 150))[2..5],
            ["✓150%", "125%", "100%"]
        );
        // Set with the slider to something the menu doesn't offer.
        assert!(!texts(&volume_items(63, false, 100)).join("").contains('✓'));
    }

    #[test]
    fn both_at_once_show_both() {
        let status = Status {
            sharing: sharing(false),
            watching: watching(true),
            ..Default::default()
        };
        let items = texts(&menu(&status, &[], &MutedApps::default()));
        assert!(items.contains(&"Stop broadcasting".to_string()));
        assert!(items.contains(&"Stop watching".to_string()));
        assert_eq!(
            tooltip(&status),
            "Peeroxide\nSharing your screen · 1 viewer\nWatching Ana"
        );
    }

    #[test]
    fn names_from_the_network_are_one_short_plain_line() {
        assert_eq!(clean("  Ana\r\nQuit\tnow\u{202e}\u{7}  "), "Ana  Quit now");
        assert_eq!(clean("José 🎮"), "José 🎮");
        let long = clean(&"x".repeat(500));
        assert_eq!(long.chars().count(), MAX_NAME);
        assert!(long.ends_with('…'));
    }

    #[test]
    fn closing_only_hides_what_the_icon_can_bring_back() {
        assert_eq!(on_close(false, true), Close::ToTray);
        assert_eq!(on_close(false, false), Close::Quit, "no icon (NFR-17)");
        assert_eq!(on_close(true, true), Close::Quit, "asked to quit");
    }

    #[test]
    fn the_dot_marks_a_broadcast() {
        let picture = egui::IconData {
            rgba: [10, 20, 30, 255].repeat(64 * 64),
            width: 64,
            height: 64,
        };
        let idle = draw(&picture, 16, false);
        assert_eq!(idle.rgba, [10, 20, 30, 255].repeat(16 * 16));
        let live = draw(&picture, 16, true);
        let at = |x: usize, y: usize| &live.rgba[(y * 16 + x) * 4..][..4];
        assert_eq!(at(11, 11), [237, 66, 69, 255]);
        assert_eq!(at(2, 2), [10, 20, 30, 255]);
    }
}
