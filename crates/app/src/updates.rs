//! Updating while running (UC-15): looks for a newer version now and then, and installs it when
//! the user asks. The work is `peeroxide_update`'s, the same as at start (UC-09).

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, OnceLock};
use std::thread::JoinHandle;
use std::time::{Duration, SystemTime};

use eframe::egui;
use peeroxide_update::{Config, Outcome, Release, Step, UpdateError, Version};

pub const CHECK_EVERY: Duration = Duration::from_secs(12 * 60 * 60);
const RETRY_AFTER: Duration = Duration::from_secs(60 * 60);
/// When the check at start was skipped or failed.
const SOON: Duration = Duration::from_secs(60);
/// The longest nap between looks at the clock.
const NAP: Duration = Duration::from_secs(60);

/// Set when the app closes to come back as the version just installed: what to start.
pub type Restart = Arc<OnceLock<(PathBuf, Version)>>;

#[derive(Clone, Debug, Default, PartialEq)]
pub enum State {
    /// No newer version that we know of.
    #[default]
    None,
    Available(Version),
    Working {
        version: Version,
        step: Step,
    },
    /// Installed: runs after a restart.
    Ready(Version),
}

impl State {
    /// What the button (and the tray's menu) says, and whether it can be clicked. `None` when
    /// there's nothing to show.
    pub fn button(&self) -> Option<(String, bool)> {
        match self {
            Self::None => None,
            Self::Available(v) => Some((format!("Update to {v}"), true)),
            Self::Working { step, .. } => Some((progress(step), false)),
            Self::Ready(_) => Some(("Restart to update".into(), true)),
        }
    }

    /// A check's result. While installing, and after, there's nothing more to learn.
    fn checked(&mut self, found: Option<Version>) {
        if matches!(self, Self::None | Self::Available(_)) {
            *self = found.map_or(Self::None, Self::Available);
        }
    }

    /// The end of an installation. A failure leaves the button there to try again.
    fn finished(&mut self, outcome: &Outcome) {
        let Self::Working { version, .. } = self else {
            return;
        };
        *self = match outcome {
            Outcome::Installed(release) => Self::Ready(release.version.clone()),
            Outcome::UpToDate => Self::None,
            Outcome::NotInstalled { release, .. } => Self::Available(release.version.clone()),
            Outcome::Skipped | Outcome::Busy | Outcome::CheckFailed(_) => {
                Self::Available(version.clone())
            }
        };
    }
}

fn progress(step: &Step) -> String {
    match step {
        Step::Checking => "Updating…".into(),
        Step::Downloading { done, total, .. } => {
            let percent = (done.min(total) * 100).checked_div(*total).unwrap_or(0);
            format!("Downloading {percent}%")
        }
        Step::Verifying => "Verifying…".into(),
        Step::Installing => "Installing…".into(),
    }
}

/// Whether `wait` has passed since `last`, by the system's clock: unlike a timer, it goes on
/// while the PC sleeps. A clock set back counts as passed, so it can't stop the checks.
fn is_due(last: SystemTime, wait: Duration, now: SystemTime) -> bool {
    now.duration_since(last)
        .map_or(true, |passed| passed >= wait)
}

enum Msg {
    Checked(Option<Version>),
    Step(Step),
    Done(Outcome),
}

/// Dropping it stops the checks; a download in progress is given up.
pub struct Updates {
    state: State,
    msgs: Receiver<Msg>,
    /// Asks the thread to install. Taken on drop, which ends it.
    install: Option<Sender<()>>,
    cancel: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    exe: PathBuf,
    restart: Restart,
}

impl Updates {
    /// `checked` is whether the check at start got an answer. `every` is [`CHECK_EVERY`], except
    /// in tests.
    pub fn start(
        cfg: Config,
        checked: bool,
        every: Duration,
        restart: Restart,
        ctx: egui::Context,
    ) -> std::io::Result<Self> {
        let (tx, msgs) = channel();
        let (install, asked) = channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let exe = cfg.exe.clone();
        let first = if checked { every } else { SOON.min(every) };
        let thread = std::thread::Builder::new().name("updates".into()).spawn({
            let cancel = cancel.clone();
            move || {
                work(&cfg, &asked, &cancel, first, every, |msg| {
                    let _ = tx.send(msg);
                    ctx.request_repaint_of(egui::ViewportId::ROOT);
                });
            }
        })?;
        Ok(Self {
            state: State::None,
            msgs,
            install: Some(install),
            cancel,
            thread: Some(thread),
            exe,
            restart,
        })
    }

    pub fn state(&self) -> &State {
        &self.state
    }

    /// Applies what the thread reported. Returns how an installation ended, once.
    pub fn poll(&mut self) -> Option<Outcome> {
        let mut outcome = None;
        while let Ok(msg) = self.msgs.try_recv() {
            match msg {
                Msg::Checked(found) => self.state.checked(found),
                Msg::Step(new) => {
                    if let State::Working { step, .. } = &mut self.state {
                        *step = new;
                    }
                }
                Msg::Done(done) => {
                    self.state.finished(&done);
                    outcome = Some(done);
                }
            }
        }
        outcome
    }

    pub fn install(&mut self) {
        if let State::Available(version) = &self.state
            && let Some(install) = &self.install
            && install.send(()).is_ok()
        {
            tracing::info!(%version, "update asked for");
            self.state = State::Working {
                version: version.clone(),
                step: Step::Checking,
            };
        }
    }

    /// Has the new version started once this one has shut down completely. The caller closes
    /// the app.
    pub fn restart(&self) {
        if let State::Ready(version) = &self.state {
            let _ = self.restart.set((self.exe.clone(), version.clone()));
        }
    }
}

impl Drop for Updates {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
        self.install = None;
        // Never stop halfway through replacing the exe. A check, which can take seconds and
        // changes nothing, isn't waited for.
        if matches!(self.state, State::Working { .. })
            && let Some(thread) = self.thread.take()
        {
            let _ = thread.join();
        }
    }
}

/// The thread: checks when it's time and installs when asked, never both at once.
fn work(
    cfg: &Config,
    asked: &Receiver<()>,
    cancel: &AtomicBool,
    first: Duration,
    every: Duration,
    report: impl Fn(Msg),
) {
    let mut last = SystemTime::now();
    let mut wait = first;
    loop {
        match asked.recv_timeout(NAP.min(wait)) {
            Ok(()) => {
                let outcome = peeroxide_update::run(cfg, cancel, |step| report(Msg::Step(step)));
                let installed = matches!(outcome, Outcome::Installed(_));
                report(Msg::Done(outcome));
                if installed {
                    return;
                }
            }
            Err(RecvTimeoutError::Disconnected) => return,
            Err(RecvTimeoutError::Timeout) => {
                if !is_due(last, wait, SystemTime::now()) {
                    continue;
                }
                let found = peeroxide_update::check(cfg);
                last = SystemTime::now();
                wait = if found.is_ok() {
                    every
                } else {
                    RETRY_AFTER.min(every)
                };
                match found {
                    Ok(release) => report(Msg::Checked(release.map(|r| r.version))),
                    // Nobody asked, so nobody is told.
                    Err(e) => tracing::info!("update check failed: {e}"),
                }
            }
        }
    }
}

/// Something to tell the user about an update that wasn't installed.
pub struct Note {
    pub text: String,
    pub link: Option<String>,
}

/// How a failed installation is explained; the details are in the log.
pub fn failure(outcome: &Outcome) -> Option<Note> {
    let note = |text: &str| {
        Some(Note {
            text: text.into(),
            link: None,
        })
    };
    match outcome {
        Outcome::Installed(_) | Outcome::UpToDate | Outcome::Skipped => None,
        Outcome::Busy => note("Another Peeroxide is updating. Try again in a moment."),
        Outcome::CheckFailed(_) => note("Couldn't download the update. Try again later."),
        Outcome::NotInstalled { release, error } => Some(not_installed(release, error)),
    }
}

/// What to tell the user when a newer version exists but wasn't installed.
pub fn not_installed(release: &Release, error: &UpdateError) -> Note {
    let version = &release.version;
    let link = Some(release.page_url.clone());
    match error {
        // Something is wrong with the published update itself: don't send people to download it.
        UpdateError::Verification(_) => Note {
            text: format!(
                "The update to {version} was rejected because its signature is invalid. Keep \
                 using this version and tell whoever publishes Peeroxide."
            ),
            link: None,
        },
        UpdateError::NotWritable(_) => Note {
            text: format!("Version {version} is available, but this folder can't be updated."),
            link,
        },
        _ => Note {
            text: format!("Version {version} is available but couldn't be installed."),
            link,
        },
    }
}

#[cfg(test)]
mod tests {
    use peeroxide_update::Asset;

    use super::*;

    fn release(minor: u64) -> Release {
        let asset = || Asset {
            name: "p".into(),
            size: 1,
            url: "https://example.com/p".into(),
        };
        Release {
            version: Version::new(0, minor, 0),
            tag: "t".into(),
            page_url: "https://example.com/t".into(),
            package: asset(),
            signature: asset(),
        }
    }

    fn working() -> State {
        State::Working {
            version: Version::new(0, 7, 0),
            step: Step::Checking,
        }
    }

    #[test]
    fn the_button_only_shows_with_an_update() {
        let mut s = State::default();
        assert_eq!(s.button(), None);
        s.checked(Some(Version::new(0, 7, 0)));
        assert_eq!(s.button(), Some(("Update to 0.7.0".into(), true)));
        s.checked(Some(Version::new(0, 8, 0)));
        assert_eq!(s.button(), Some(("Update to 0.8.0".into(), true)));
        s.checked(None);
        assert_eq!(s.button(), None, "the release was withdrawn");
    }

    #[test]
    fn it_shows_the_progress_and_cant_be_clicked_twice() {
        let step = |step| State::Working {
            version: Version::new(0, 7, 0),
            step,
        };
        let downloading = |done, total| Step::Downloading {
            version: Version::new(0, 7, 0),
            done,
            total,
        };
        assert_eq!(
            step(downloading(45, 100)).button(),
            Some(("Downloading 45%".into(), false))
        );
        assert_eq!(
            step(downloading(5, 0)).button(),
            Some(("Downloading 0%".into(), false))
        );
        assert_eq!(
            step(Step::Verifying).button(),
            Some(("Verifying…".into(), false))
        );
    }

    #[test]
    fn installing_ends_ready_or_back_at_the_button() {
        let after = |outcome: Outcome| {
            let mut s = working();
            s.finished(&outcome);
            s
        };
        let available = State::Available(Version::new(0, 7, 0));
        assert_eq!(
            after(Outcome::Installed(release(8))),
            State::Ready(Version::new(0, 8, 0)),
            "a newer one came out in between"
        );
        assert_eq!(after(Outcome::UpToDate), State::None);
        assert_eq!(after(Outcome::Busy), available);
        assert_eq!(
            after(Outcome::CheckFailed(UpdateError::RateLimited)),
            available
        );
        assert_eq!(
            after(Outcome::NotInstalled {
                release: release(7),
                error: UpdateError::TooLarge
            }),
            available
        );
    }

    #[test]
    fn a_check_never_disturbs_an_installation() {
        for mut s in [working(), State::Ready(Version::new(0, 7, 0))] {
            let before = s.clone();
            s.checked(None);
            s.checked(Some(Version::new(0, 9, 0)));
            assert_eq!(s, before);
        }
    }

    #[test]
    fn checks_go_by_the_clock_on_the_wall() {
        let now = SystemTime::now();
        assert!(!is_due(now, CHECK_EVERY, now));
        assert!(!is_due(now - Duration::from_secs(3600), CHECK_EVERY, now));
        assert!(is_due(now - CHECK_EVERY, CHECK_EVERY, now), "slept through");
        assert!(is_due(now + CHECK_EVERY, CHECK_EVERY, now), "set back");
    }

    #[test]
    fn failures_are_explained() {
        let text = |o: &Outcome| failure(o).map(|n| n.text);
        assert!(text(&Outcome::Installed(release(7))).is_none());
        assert!(text(&Outcome::Busy).unwrap().contains("Another Peeroxide"));
        let refused = failure(&Outcome::NotInstalled {
            release: release(7),
            error: UpdateError::Verification("bad".into()),
        });
        assert!(refused.unwrap().link.is_none(), "not worth downloading");
        let read_only = failure(&Outcome::NotInstalled {
            release: release(7),
            error: UpdateError::NotWritable("denied".into()),
        });
        assert!(read_only.unwrap().link.is_some());
    }
}
