//! "What's new" (FR-25): reads the changelog built into the app, and decides when it opens by
//! itself.

use std::sync::LazyLock;

use peeroxide_update::Version;

/// The whole file is part of the (signed) executable: showing it never touches the network.
static CHANGELOG: LazyLock<Vec<Release>> =
    LazyLock::new(|| parse(include_str!("../../../CHANGELOG.md")));

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    pub version: Version,
    pub date: String,
    pub items: Vec<Vec<Span>>,
}

/// A piece of an item's text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Span {
    pub text: String,
    pub bold: bool,
}

/// Every version, newest first.
pub fn all() -> &'static [Release] {
    &CHANGELOG
}

pub fn current() -> Version {
    Version::parse(env!("CARGO_PKG_VERSION")).expect("crate version is semver")
}

/// What to show when the app opens.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OnStart {
    /// Seen already, or there's nothing "new" to someone who just installed it.
    Nothing,
    /// Everything after this version (`None`: only the current one, when it isn't known what
    /// was used before).
    Since(Option<Version>),
}

/// `seen` is the last version whose news were shown, as saved. `new_install` is whether this is
/// the first time the app runs with this data.
pub fn on_start(seen: Option<&str>, new_install: bool, current: &Version) -> OnStart {
    if new_install {
        return OnStart::Nothing;
    }
    // Versions up to 0.6.4 didn't save it; a damaged value counts as unknown too.
    match seen.and_then(|v| Version::parse(v).ok()) {
        Some(seen) if seen >= *current => OnStart::Nothing,
        seen => OnStart::Since(seen),
    }
}

/// The versions after `since` up to `current`.
pub fn news<'a>(
    releases: &'a [Release],
    since: Option<&Version>,
    current: &Version,
) -> Vec<&'a Release> {
    releases
        .iter()
        .filter(|r| match since {
            Some(since) => r.version > *since && r.version <= *current,
            None => r.version == *current,
        })
        .collect()
}

/// Reads `## X.Y.Z - date` headings and the `- ` items under them; the rest is for people
/// reading the file itself.
fn parse(text: &str) -> Vec<Release> {
    let mut releases: Vec<Release> = Vec::new();
    let mut in_release = false;
    for line in text.lines() {
        if let Some(heading) = line.strip_prefix("## ") {
            let (version, date) = heading.split_once(" - ").unwrap_or((heading, ""));
            let version = Version::parse(version.trim());
            in_release = version.is_ok();
            if let Ok(version) = version {
                releases.push(Release {
                    version,
                    date: date.trim().to_owned(),
                    items: Vec::new(),
                });
            }
        } else if let Some(item) = line.strip_prefix("- ")
            && in_release
            && let Some(release) = releases.last_mut()
        {
            release.items.push(spans(item.trim()));
        }
    }
    releases
}

fn spans(item: &str) -> Vec<Span> {
    item.split("**")
        .enumerate()
        .filter(|(_, text)| !text.is_empty())
        .map(|(i, text)| Span {
            text: text.to_owned(),
            bold: i % 2 == 1,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(text: &str) -> Version {
        Version::parse(text).unwrap()
    }

    /// A release can't go out without its news: this fails right after a version bump until the
    /// section is written.
    #[test]
    fn the_current_version_comes_first() {
        let newest = all().first().expect("a release");
        assert_eq!(
            newest.version,
            current(),
            "CHANGELOG.md needs a section for this version, at the top"
        );
    }

    #[test]
    fn the_whole_file_is_understood() {
        let text = include_str!("../../../CHANGELOG.md");
        let headings = text
            .lines()
            .filter(|l| l.starts_with("## ") && *l != "## Unreleased")
            .count();
        assert_eq!(all().len(), headings, "a heading that isn't X.Y.Z - date");
        assert!(all().is_sorted_by(|a, b| a.version > b.version));
        for r in all() {
            assert!(!r.items.is_empty(), "{} has no items", r.version);
            let date: Vec<&str> = r.date.split('-').collect();
            assert!(
                date.len() == 3 && r.date.len() == 10,
                "{}: {:?} isn't a date",
                r.version,
                r.date
            );
            for span in r.items.iter().flatten() {
                assert!(
                    !span.text.contains(['*', '`', '[']),
                    "only bold is supported: {:?}",
                    span.text
                );
            }
        }
        for line in text.lines().filter(|l| l.contains("**")) {
            assert_eq!(line.matches("**").count() % 2, 0, "unclosed bold: {line}");
        }
    }

    #[test]
    fn reads_headings_items_and_bold() {
        let releases = parse(
            "# Changelog\n\nintro\n- not an item\n\n## 1.2.0 - 2026-01-02\n\n- **Sound:** on. **Off** too\n- plain\n\n## Unreleased\n- later\n",
        );
        assert_eq!(releases.len(), 1);
        assert_eq!(releases[0].date, "2026-01-02");
        let bold: Vec<(&str, bool)> = releases[0].items[0]
            .iter()
            .map(|s| (s.text.as_str(), s.bold))
            .collect();
        assert_eq!(
            bold,
            [
                ("Sound:", true),
                (" on. ", false),
                ("Off", true),
                (" too", false)
            ]
        );
        assert_eq!(releases[0].items.len(), 2);
    }

    #[test]
    fn opens_once_per_version_and_not_on_a_new_install() {
        let now = v("0.6.5");
        assert_eq!(on_start(None, true, &now), OnStart::Nothing);
        assert_eq!(on_start(Some("0.6.5"), false, &now), OnStart::Nothing);
        assert_eq!(
            on_start(Some("0.7.0"), false, &now),
            OnStart::Nothing,
            "an older version put back by hand"
        );
        assert_eq!(
            on_start(Some("0.6.3"), false, &now),
            OnStart::Since(Some(v("0.6.3")))
        );
        assert_eq!(
            on_start(None, false, &now),
            OnStart::Since(None),
            "updated from 0.6.4 or older, which didn't save it"
        );
        assert_eq!(on_start(Some("junk"), false, &now), OnStart::Since(None));
    }

    #[test]
    fn skipped_versions_are_shown_together() {
        let releases =
            parse("## 0.6.6 - d\n- d\n## 0.6.5 - d\n- c\n## 0.6.4 - d\n- b\n## 0.6.3 - d\n- a\n");
        let shown = |since: Option<&str>| -> Vec<String> {
            news(&releases, since.map(v).as_ref(), &v("0.6.5"))
                .iter()
                .map(|r| r.version.to_string())
                .collect()
        };
        assert_eq!(shown(Some("0.6.3")), ["0.6.5", "0.6.4"]);
        assert_eq!(shown(None), ["0.6.5"]);
    }
}
