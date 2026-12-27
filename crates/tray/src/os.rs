//! The Win32 side: a hidden window on its own thread owns the icon and its menu.
//!
//! Any program of the same user can send messages to that window (AC-17), so no message carries
//! an action: the worst one can do is open the app. What was picked in the menu comes back from
//! `TrackPopupMenuEx` itself.
#![allow(unsafe_code)]

use std::cell::Cell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use anyhow::Context;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIIF_NOSOUND, NIIF_USER, NIM_ADD,
    NIM_DELETE, NIM_MODIFY, NIM_SETVERSION, NIN_BALLOONUSERCLICK, NIN_SELECT, NOTIFYICON_VERSION_4,
    NOTIFYICONDATAW, Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, AppendMenuW, CREATESTRUCTW, ChangeWindowMessageFilterEx, CreateIcon,
    CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyIcon, DestroyMenu, DestroyWindow,
    DispatchMessageW, EndMenu, FindWindowW, GWLP_USERDATA, GetMessageW, GetSystemMetrics,
    GetWindowLongPtrW, GetWindowThreadProcessId, HICON, HMENU, KillTimer, MF_CHECKED, MF_GRAYED,
    MF_POPUP, MF_SEPARATOR, MF_STRING, MSG, MSGFLT_ALLOW, PostMessageW, PostQuitMessage,
    RegisterClassW, RegisterWindowMessageW, SM_CXSMICON, SMTO_ABORTIFHUNG, SendMessageTimeoutW,
    SetForegroundWindow, SetMenuDefaultItem, SetTimer, SetWindowLongPtrW, TPM_BOTTOMALIGN,
    TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTBUTTON, TrackPopupMenuEx, TranslateMessage, WM_APP,
    WM_CLOSE, WM_CONTEXTMENU, WM_NCCREATE, WM_NULL, WM_TIMER, WNDCLASSW, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_OVERLAPPED,
};
use windows::core::{BOOL, HSTRING, PCWSTR, w};

use crate::{Entry, Icon, fill};

const CLASS: PCWSTR = w!("PeeroxideTray");
/// From the icon: what happened is in the low half of `lparam`.
const WM_ICON: u32 = WM_APP + 1;
/// From [`Tray::update`]: look at the shared state again.
const WM_SYNC: u32 = WM_APP + 2;
/// `NIN_SELECT` from the keyboard; missing from the `windows` crate.
const NIN_KEYSELECT: u32 = NIN_SELECT + 1;
/// What a running copy answers when asked to open.
const OPENING: isize = 0x0050_4545;
const ANSWER_WITHIN_MS: u32 = 2000;
const ICON_ID: u32 = 1;
const RETRY_TIMER: usize = 1;
const RETRY_EVERY_MS: u32 = 5000;

pub(crate) enum Signal<'a> {
    Open,
    Lost,
    /// Shows the entries and returns the id of the one picked, or 0.
    Menu(&'a dyn Fn(&[Entry]) -> usize),
}

type Handler = Box<dyn Fn(Signal<'_>) + Send>;

/// What the icon should look like, set from any thread.
pub(crate) struct State {
    /// A new picture, until the tray's thread takes it.
    pub icon: Option<Icon>,
    pub tooltip: String,
    /// Title and text of notifications not shown yet.
    pub notices: Vec<(String, String)>,
}

struct Shared {
    state: Mutex<State>,
    registered: AtomicBool,
    stop: AtomicBool,
}

pub(crate) struct Tray {
    shared: Arc<Shared>,
    /// The hidden window's handle, only used to post messages to it.
    hwnd: isize,
    thread: Option<JoinHandle<()>>,
}

impl Tray {
    pub fn start(
        title: String,
        icon: Icon,
        tooltip: &str,
        handler: Handler,
    ) -> anyhow::Result<Self> {
        let shared = Arc::new(Shared {
            state: Mutex::new(State {
                icon: Some(icon),
                tooltip: tooltip.to_owned(),
                notices: Vec::new(),
            }),
            registered: AtomicBool::new(false),
            stop: AtomicBool::new(false),
        });
        let (tx, rx) = channel();
        let thread = std::thread::Builder::new()
            .name("tray".into())
            .spawn({
                let shared = shared.clone();
                move || run(&title, shared, handler, &tx)
            })
            .context("could not start the tray thread")?;
        let hwnd = rx.recv().context("the tray thread ended early")??;
        Ok(Self {
            shared,
            hwnd,
            thread: Some(thread),
        })
    }

    pub fn is_registered(&self) -> bool {
        self.shared.registered.load(Ordering::Relaxed)
    }

    pub fn update(&self, change: impl FnOnce(&mut State)) {
        change(&mut self.shared.state.lock().unwrap());
        self.wake();
    }

    fn wake(&self) {
        // SAFETY: posting to a window that is gone only fails.
        let _ = unsafe {
            PostMessageW(
                Some(HWND(self.hwnd as *mut _)),
                WM_SYNC,
                WPARAM(0),
                LPARAM(0),
            )
        };
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Relaxed);
        self.wake();
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// Owned by the tray's thread; the window procedure reaches it through the window. It can be
/// entered again while a menu is open, hence the cells.
struct Window {
    shared: Arc<Shared>,
    handler: Handler,
    icon: Cell<HICON>,
    menu_open: Cell<bool>,
    /// Sent to every window when the taskbar starts (again).
    taskbar_created: u32,
    open_message: u32,
}

fn open_message() -> u32 {
    // SAFETY: a constant, zero-terminated string.
    unsafe { RegisterWindowMessageW(w!("PeeroxideOpen")) }
}

fn run(title: &str, shared: Arc<Shared>, handler: Handler, ready: &Sender<anyhow::Result<isize>>) {
    // SAFETY: a constant, zero-terminated string.
    let taskbar_created = unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) };
    let window = Box::new(Window {
        shared,
        handler,
        icon: Cell::new(HICON::default()),
        menu_open: Cell::new(false),
        taskbar_created,
        open_message: open_message(),
    });
    let hwnd = match create(title, &window) {
        Ok(hwnd) => hwnd,
        Err(e) => {
            let _ = ready.send(Err(e));
            return;
        }
    };
    window.apply_icon(hwnd);
    window.register(hwnd);
    let _ = ready.send(Ok(hwnd.0 as isize));

    let mut msg = MSG::default();
    // SAFETY: plain message loop; `msg` outlives each call. 0 is WM_QUIT and -1 an error.
    unsafe {
        while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }

    window.shared.registered.store(false, Ordering::Relaxed);
    // SAFETY: the window and the icon are this thread's own. `window` is dropped after them.
    unsafe {
        let _ = Shell_NotifyIconW(NIM_DELETE, &data(hwnd));
        let _ = DestroyWindow(hwnd);
        let _ = DestroyIcon(window.icon.get());
    }
    if !window.shared.stop.load(Ordering::Relaxed) {
        tracing::warn!("the tray icon's thread ended by itself");
        (window.handler)(Signal::Lost);
    }
}

/// The hidden window. A normal one, not message-only: those don't get `TaskbarCreated`.
fn create(title: &str, window: &Window) -> anyhow::Result<HWND> {
    // SAFETY: the class name is a constant and the title outlives the call. `window` is boxed by
    // the caller and outlives the window.
    unsafe {
        let instance = GetModuleHandleW(None).context("no module handle")?;
        // Fails when the class exists already, from an earlier tray: that one is the same.
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: instance.into(),
            lpszClassName: CLASS,
            ..Default::default()
        });
        let hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            CLASS,
            &HSTRING::from(title),
            WS_OVERLAPPED,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(instance.into()),
            Some(std::ptr::from_ref(window).cast()),
        )
        .context("could not create the tray's window")?;
        // An elevated Peeroxide must still hear from the taskbar and from a normal copy.
        for message in [window.taskbar_created, window.open_message, WM_ICON] {
            let _ = ChangeWindowMessageFilterEx(hwnd, message, MSGFLT_ALLOW, None);
        }
        Ok(hwnd)
    }
}

unsafe extern "system" fn window_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    // SAFETY: the pointer is the `Window` given to CreateWindowExW, which outlives the window.
    // Only shared references to it are ever made.
    unsafe {
        if msg == WM_NCCREATE {
            let create = &*(lp.0 as *const CREATESTRUCTW);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, create.lpCreateParams as isize);
        }
        let window = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const Window;
        if let Some(window) = window.as_ref()
            && let Some(result) = window.message(hwnd, msg, wp, lp)
        {
            return result;
        }
        DefWindowProcW(hwnd, msg, wp, lp)
    }
}

fn data(hwnd: HWND) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: ICON_ID,
        ..Default::default()
    }
}

impl Window {
    /// `None` leaves the message to Windows.
    fn message(&self, hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
        match msg {
            WM_ICON => match lp.0 as u32 & 0xffff {
                NIN_SELECT | NIN_KEYSELECT | NIN_BALLOONUSERCLICK => (self.handler)(Signal::Open),
                WM_CONTEXTMENU => {
                    // Signed: monitors left of or above the main one have negative coordinates.
                    let x = i32::from(wp.0 as u16 as i16);
                    let y = i32::from((wp.0 >> 16) as u16 as i16);
                    self.menu(hwnd, POINT { x, y });
                }
                _ => {}
            },
            WM_SYNC => {
                if self.shared.stop.load(Ordering::Relaxed) {
                    // SAFETY: closes this thread's menu, if any, then ends its message loop.
                    unsafe {
                        let _ = EndMenu();
                        PostQuitMessage(0);
                    }
                } else {
                    self.apply_icon(hwnd);
                    self.sync(hwnd);
                }
            }
            WM_TIMER if wp.0 == RETRY_TIMER => self.register(hwnd),
            // Not from us: the window only goes away with the tray.
            WM_CLOSE => {}
            _ if msg == self.taskbar_created => {
                tracing::info!("the taskbar restarted; adding the tray icon again");
                self.register(hwnd);
            }
            _ if msg == self.open_message => {
                (self.handler)(Signal::Open);
                return Some(LRESULT(OPENING));
            }
            _ => return None,
        }
        Some(LRESULT(0))
    }

    /// Turns a new picture into the icon to show.
    fn apply_icon(&self, hwnd: HWND) {
        let Some(icon) = self.shared.state.lock().unwrap().icon.take() else {
            return;
        };
        match to_hicon(&icon) {
            Ok(new) => {
                let old = self.icon.replace(new);
                if self.shared.registered.load(Ordering::Relaxed) {
                    self.sync(hwnd);
                }
                if !old.is_invalid() {
                    // SAFETY: made by `to_hicon`, and the taskbar has the new one by now.
                    let _ = unsafe { DestroyIcon(old) };
                }
            }
            Err(e) => tracing::warn!("could not make the tray icon: {e:#}"),
        }
    }

    fn full_data(&self, hwnd: HWND) -> NOTIFYICONDATAW {
        NOTIFYICONDATAW {
            // Version 4 leaves the tooltip to the app unless NIF_SHOWTIP asks for it.
            uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP,
            uCallbackMessage: WM_ICON,
            hIcon: self.icon.get(),
            szTip: fill(&self.shared.state.lock().unwrap().tooltip),
            ..data(hwnd)
        }
    }

    /// Adds the icon, now or (when the taskbar isn't ready) every few seconds until it works.
    fn register(&self, hwnd: HWND) {
        let mut nid = self.full_data(hwnd);
        // SAFETY: `nid` is complete and outlives the calls.
        let added = unsafe {
            // Modifying succeeds if an earlier add did work but was reported as timed out.
            Shell_NotifyIconW(NIM_ADD, &nid).as_bool()
                || Shell_NotifyIconW(NIM_MODIFY, &nid).as_bool()
        };
        self.shared.registered.store(added, Ordering::Relaxed);
        // SAFETY: the timer belongs to our own window.
        unsafe {
            if added {
                nid.Anonymous.uVersion = NOTIFYICON_VERSION_4;
                let _ = Shell_NotifyIconW(NIM_SETVERSION, &nid);
                let _ = KillTimer(Some(hwnd), RETRY_TIMER);
            } else {
                tracing::debug!("Windows didn't take the tray icon; trying again");
                SetTimer(Some(hwnd), RETRY_TIMER, RETRY_EVERY_MS, None);
            }
        }
        if added {
            self.sync(hwnd);
        }
    }

    /// Shows the current picture and tooltip, and any waiting notification.
    fn sync(&self, hwnd: HWND) {
        if !self.shared.registered.load(Ordering::Relaxed) {
            return;
        }
        // SAFETY: complete structures that outlive the calls.
        if !unsafe { Shell_NotifyIconW(NIM_MODIFY, &self.full_data(hwnd)) }.as_bool() {
            // The icon is gone (the taskbar crashed, say): add it again.
            tracing::info!("the tray icon is missing; adding it again");
            self.shared.registered.store(false, Ordering::Relaxed);
            // SAFETY: the timer belongs to our own window.
            unsafe { SetTimer(Some(hwnd), RETRY_TIMER, 100, None) };
            return;
        }
        let notices = std::mem::take(&mut self.shared.state.lock().unwrap().notices);
        for (title, text) in notices {
            let nid = NOTIFYICONDATAW {
                uFlags: NIF_INFO,
                szInfo: fill(&text),
                szInfoTitle: fill(&title),
                // Silent: it would be heard in a shared monitor's sound.
                dwInfoFlags: NIIF_USER | NIIF_NOSOUND,
                ..data(hwnd)
            };
            // SAFETY: as above.
            if !unsafe { Shell_NotifyIconW(NIM_MODIFY, &nid) }.as_bool() {
                tracing::warn!("Windows didn't take a notification");
            }
        }
    }

    fn menu(&self, hwnd: HWND, at: POINT) {
        if self.menu_open.replace(true) {
            return;
        }
        (self.handler)(Signal::Menu(&|entries| {
            show_menu(hwnd, at, entries).unwrap_or_else(|e| {
                tracing::warn!("could not show the tray menu: {e:#}");
                0
            })
        }));
        self.menu_open.set(false);
    }
}

fn show_menu(hwnd: HWND, at: POINT, entries: &[Entry]) -> anyhow::Result<usize> {
    // SAFETY: the menu is destroyed (with its submenus) after it closed; the window is ours.
    unsafe {
        let menu = CreatePopupMenu().context("creating the menu")?;
        let picked = append(menu, entries).map(|()| {
            // Without this, the menu doesn't close on a click elsewhere; the message after it
            // is what the documentation asks for, for the same reason.
            let _ = SetForegroundWindow(hwnd);
            let flags = TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON | TPM_BOTTOMALIGN;
            let BOOL(id) = TrackPopupMenuEx(menu, flags.0, at.x, at.y, hwnd, None);
            let _ = PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0));
            id as usize
        });
        let _ = DestroyMenu(menu);
        picked
    }
}

fn append(menu: HMENU, entries: &[Entry]) -> anyhow::Result<()> {
    for entry in entries {
        // SAFETY: the strings outlive the calls, which copy them. A submenu belongs to its
        // parent once appended.
        unsafe {
            match entry {
                Entry::Separator => AppendMenuW(menu, MF_SEPARATOR, 0, None)?,
                Entry::Label(text) => {
                    AppendMenuW(menu, MF_STRING | MF_GRAYED, 0, &HSTRING::from(text))?;
                }
                Entry::Action {
                    id,
                    text,
                    checked,
                    default,
                } => {
                    let check = if *checked { MF_CHECKED } else { MF_STRING };
                    AppendMenuW(menu, MF_STRING | check, *id, &HSTRING::from(text))?;
                    if *default {
                        SetMenuDefaultItem(menu, *id as u32, 0)?;
                    }
                }
                Entry::Submenu(text, entries) => {
                    let sub = CreatePopupMenu()?;
                    let added = append(sub, entries).and_then(|()| {
                        AppendMenuW(menu, MF_POPUP, sub.0 as usize, &HSTRING::from(text))
                            .map_err(Into::into)
                    });
                    if added.is_err() {
                        let _ = DestroyMenu(sub);
                    }
                    added?;
                }
            }
        }
    }
    Ok(())
}

fn to_hicon(icon: &Icon) -> anyhow::Result<HICON> {
    let size = icon.size as usize;
    anyhow::ensure!(
        (1..=256).contains(&size) && icon.rgba.len() == size * size * 4,
        "not a {size}×{size} picture"
    );
    let bgra: Vec<u8> = icon
        .rgba
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|&[r, g, b, a]| [b, g, r, a])
        .collect();
    // Ignored for icons with transparency, but it has to be there: a bit per pixel, in rows of
    // whole 16-bit words.
    let mask = vec![0u8; size.div_ceil(16) * 2 * size];
    // SAFETY: both buffers have the sizes these dimensions call for.
    unsafe {
        CreateIcon(
            None,
            size as i32,
            size as i32,
            1,
            32,
            mask.as_ptr(),
            bgra.as_ptr(),
        )
    }
    .context("CreateIcon")
}

pub(crate) fn icon_size() -> u32 {
    // SAFETY: no arguments to get wrong.
    let size = unsafe { GetSystemMetrics(SM_CXSMICON) };
    u32::try_from(size).unwrap_or_default().clamp(16, 256)
}

pub(crate) fn activate_running(title: &str) -> bool {
    // SAFETY: the strings and `answer` outlive the calls.
    unsafe {
        let Ok(hwnd) = FindWindowW(CLASS, &HSTRING::from(title)) else {
            return false;
        };
        // We were just started, so we may take the foreground: pass that on to the running copy.
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        let _ = AllowSetForegroundWindow(pid);
        let mut answer = 0;
        let sent = SendMessageTimeoutW(
            hwnd,
            open_message(),
            WPARAM(0),
            LPARAM(0),
            SMTO_ABORTIFHUNG,
            ANSWER_WITHIN_MS,
            Some(&mut answer),
        );
        sent.0 != 0 && answer as isize == OPENING
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::RecvTimeoutError;
    use std::time::Duration;

    use super::*;
    use crate::{Event, Item};

    fn picture() -> Icon {
        Icon {
            size: 16,
            rgba: vec![200; 16 * 16 * 4],
        }
    }

    /// Needs no taskbar: the window answers whether or not Windows takes the icon.
    #[test]
    fn a_second_copy_opens_the_running_one() {
        let key = format!("test-{}", std::process::id());
        let (tx, rx) = channel();
        let tray = crate::Tray::start(
            &key,
            picture(),
            "test",
            || vec![Item::action("Quit", ())],
            move |e| tx.send(e).unwrap(),
        )
        .unwrap();
        assert!(crate::activate_running(&key));
        assert_eq!(rx.recv_timeout(Duration::from_secs(2)), Ok(Event::Open));

        // Messages from other programs neither pick an action nor close the window (AC-17).
        let hwnd = HWND(tray.inner.hwnd as *mut _);
        for message in [
            WM_CLOSE,
            windows::Win32::UI::WindowsAndMessaging::WM_COMMAND,
        ] {
            // SAFETY: a plain message to our own window.
            unsafe { PostMessageW(Some(hwnd), message, WPARAM(1), LPARAM(0)) }.unwrap();
        }
        assert_eq!(
            rx.recv_timeout(Duration::from_millis(200)),
            Err(RecvTimeoutError::Timeout)
        );
        assert!(crate::activate_running(&key));

        drop(tray);
        assert!(!crate::activate_running(&key));
        assert!(!rx.try_iter().any(|e| e == Event::Lost));
    }

    #[test]
    fn pictures_become_icons() {
        let icon = to_hicon(&picture()).unwrap();
        // SAFETY: just made.
        unsafe { DestroyIcon(icon) }.unwrap();
        assert!(
            to_hicon(&Icon {
                size: 16,
                rgba: vec![0; 3]
            })
            .is_err()
        );
    }
}
