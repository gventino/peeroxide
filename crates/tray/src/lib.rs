//! An icon in Windows' notification area (the "tray") with a menu and notifications.
//!
//! It lives on a thread of its own, so an open menu, which blocks the thread it belongs to, never
//! holds up the app's windows. The menu is asked for at the moment it opens, so it is never out
//! of date. On other systems [`Tray::start`] fails and the app does without.

#[cfg(windows)]
mod os;

/// One line of the menu. `A` is what the app gets back when it is picked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Item<A> {
    /// Text that can't be picked.
    Label(String),
    Action {
        text: String,
        action: A,
        /// A tick (or room for one) in front of the text.
        checked: bool,
        /// Shown in bold: what a click on the icon does.
        default: bool,
    },
    Submenu {
        text: String,
        items: Vec<Item<A>>,
    },
    Separator,
}

impl<A> Item<A> {
    pub fn action(text: impl Into<String>, action: A) -> Self {
        Self::check(text, action, false)
    }

    pub fn check(text: impl Into<String>, action: A, checked: bool) -> Self {
        Self::Action {
            text: text.into(),
            action,
            checked,
            default: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event<A> {
    /// The icon or a notification was clicked, or another copy of the app was started.
    Open,
    /// Picked in the menu.
    Action(A),
    /// The icon is gone and won't come back: the app must not stay hidden.
    Lost,
}

/// A square picture, 4 bytes (RGBA, not premultiplied) per pixel.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Icon {
    pub size: u32,
    pub rgba: Vec<u8>,
}

/// A menu entry with its action replaced by an id (1 and up).
#[derive(Debug, PartialEq, Eq)]
enum Entry {
    Label(String),
    Action {
        id: usize,
        text: String,
        checked: bool,
        default: bool,
    },
    Submenu(String, Vec<Entry>),
    Separator,
}

/// Numbers the actions: the action with id `n` ends up in `actions[n - 1]`.
fn number<A>(items: Vec<Item<A>>, actions: &mut Vec<A>) -> Vec<Entry> {
    items
        .into_iter()
        .map(|item| match item {
            Item::Label(text) => Entry::Label(menu_text(&text)),
            Item::Action {
                text,
                action,
                checked,
                default,
            } => {
                actions.push(action);
                Entry::Action {
                    id: actions.len(),
                    text: menu_text(&text),
                    checked,
                    default,
                }
            }
            Item::Submenu { text, items } => {
                Entry::Submenu(menu_text(&text), number(items, actions))
            }
            Item::Separator => Entry::Separator,
        })
        .collect()
}

/// Windows underlines the letter after a `&`, and moves what follows a tab to the right.
fn menu_text(text: &str) -> String {
    text.replace('\t', " ").replace('&', "&&")
}

/// `text` as UTF-16 in a fixed buffer, cut to fit with its terminating zero, and never in the
/// middle of a surrogate pair.
fn fill<const N: usize>(text: &str) -> [u16; N] {
    let mut out = [0; N];
    let mut len = 0;
    for c in text.chars() {
        let mut pair = [0; 2];
        let units = c.encode_utf16(&mut pair);
        if len + units.len() >= N {
            break;
        }
        out[len..len + units.len()].copy_from_slice(units);
        len += units.len();
    }
    out
}

/// A short name for `key` that is the same in every version of the app (FNV-1a).
fn window_title(key: &str) -> String {
    let hash = key.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    });
    format!("peeroxide-{hash:016x}")
}

/// The icon; dropping it removes it.
pub struct Tray {
    #[cfg(windows)]
    inner: os::Tray,
}

impl Tray {
    /// Puts the icon in the notification area. `key` tells this copy of the app from others (see
    /// [`activate_running`]). `menu` and `on_event` run on the tray's own thread.
    pub fn start<A: 'static>(
        key: &str,
        icon: Icon,
        tooltip: &str,
        menu: impl Fn() -> Vec<Item<A>> + Send + 'static,
        on_event: impl Fn(Event<A>) + Send + 'static,
    ) -> anyhow::Result<Self> {
        #[cfg(windows)]
        {
            // The window procedure doesn't know about `A`: it shows numbered entries and gets a
            // number back.
            let handler = move |signal: os::Signal<'_>| match signal {
                os::Signal::Open => on_event(Event::Open),
                os::Signal::Lost => on_event(Event::Lost),
                os::Signal::Menu(show) => {
                    let mut actions = Vec::new();
                    let entries = number(menu(), &mut actions);
                    let picked = show(&entries);
                    if (1..=actions.len()).contains(&picked) {
                        on_event(Event::Action(actions.swap_remove(picked - 1)));
                    }
                }
            };
            let inner = os::Tray::start(window_title(key), icon, tooltip, Box::new(handler))?;
            Ok(Self { inner })
        }
        #[cfg(not(windows))]
        {
            let _ = (key, icon, tooltip, menu, on_event);
            anyhow::bail!("the tray is only available on Windows")
        }
    }

    /// Whether Windows is showing the icon.
    pub fn is_registered(&self) -> bool {
        #[cfg(windows)]
        return self.inner.is_registered();
        #[cfg(not(windows))]
        false
    }

    pub fn set_icon(&self, icon: Icon) {
        #[cfg(windows)]
        self.inner.update(|s| s.icon = Some(icon));
        #[cfg(not(windows))]
        let _ = icon;
    }

    pub fn set_tooltip(&self, tooltip: &str) {
        #[cfg(windows)]
        self.inner.update(|s| s.tooltip = tooltip.to_owned());
        #[cfg(not(windows))]
        let _ = tooltip;
    }

    /// A Windows notification from the icon. Clicking it is an [`Event::Open`].
    pub fn notify(&self, title: &str, text: &str) {
        #[cfg(windows)]
        self.inner
            .update(|s| s.notices.push((title.to_owned(), text.to_owned())));
        #[cfg(not(windows))]
        let _ = (title, text);
    }
}

/// The side, in pixels, of the icons Windows shows in the tray at the current scale.
pub fn icon_size() -> u32 {
    #[cfg(windows)]
    return os::icon_size();
    #[cfg(not(windows))]
    16
}

/// Asks the copy of the app whose tray was started with `key` to open. `false` if there is none,
/// or if it doesn't answer properly within a moment.
pub fn activate_running(key: &str) -> bool {
    #[cfg(windows)]
    return os::activate_running(&window_title(key));
    #[cfg(not(windows))]
    {
        let _ = key;
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn actions_are_numbered_through_submenus() {
        let items = vec![
            Item::Label("Sharing".into()),
            Item::action("Open", 'o'),
            Item::Submenu {
                text: "Mute".into(),
                items: vec![Item::check("A", 'a', true), Item::check("B", 'b', false)],
            },
            Item::Separator,
            Item::action("Quit", 'q'),
        ];
        let mut actions = Vec::new();
        let entries = number(items, &mut actions);
        assert_eq!(actions, ['o', 'a', 'b', 'q']);
        assert!(matches!(entries[4], Entry::Action { id: 4, .. }));
        let Entry::Submenu(_, sub) = &entries[2] else {
            panic!("{entries:?}")
        };
        assert!(matches!(
            sub[0],
            Entry::Action {
                id: 2,
                checked: true,
                ..
            }
        ));
    }

    #[test]
    fn menu_text_shows_what_it_says() {
        assert_eq!(menu_text("R&D\tCtrl+Q"), "R&&D Ctrl+Q");
    }

    #[test]
    fn long_text_is_cut_between_characters() {
        let short: [u16; 8] = fill("abc");
        assert_eq!(short, [97, 98, 99, 0, 0, 0, 0, 0]);
        // Three units of room, and an emoji takes two.
        let cut: [u16; 4] = fill("ab😀");
        assert_eq!(cut, [97, 98, 0, 0]);
        let full: [u16; 4] = fill("abcdef");
        assert_eq!(full, [97, 98, 99, 0]);
    }

    #[test]
    fn each_key_has_its_own_stable_name() {
        assert_eq!(window_title(""), "peeroxide-cbf29ce484222325");
        assert_ne!(window_title("a"), window_title("b"));
    }

    #[test]
    fn nobody_answers_for_an_unknown_key() {
        assert!(!activate_running("no copy of the app uses this key"));
    }
}
