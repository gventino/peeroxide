//! How loud a watched stream plays (FR-16, FR-27): each broadcaster's own volume, the viewer's
//! limit above 100%, and how the slider and the tray's menu show it. In percent throughout.

use serde::{Deserialize, Deserializer};

/// How far the volume goes unless the viewer chose another limit.
pub const DEFAULT_LIMIT: u16 = 150;

/// Dragging the slider this close to 100% lands on it.
const SNAP: u16 = 3;

/// What someone starts at: the volume last used for them, or else the last one used for
/// anybody, which never boosts a person it wasn't chosen for (AC-18).
pub fn start(own: Option<u16>, last_used: u16) -> u16 {
    own.unwrap_or(last_used.min(100))
}

/// Where 100% sits on the slider, from 0 to 1: at least half of it is for turning down, however
/// high the limit.
fn hundred(limit: u16) -> f64 {
    if limit <= 100 {
        1.0
    } else {
        (100.0 / f64::from(limit)).max(0.5)
    }
}

/// The slider's position, 0 to 1.
pub fn position(percent: u16, limit: u16) -> f64 {
    let (p, mark) = (f64::from(percent.min(limit)), hundred(limit));
    if p <= 100.0 {
        p / 100.0 * mark
    } else {
        mark + (p - 100.0) / f64::from(limit - 100) * (1.0 - mark)
    }
}

/// The volume at a position the slider was dragged to.
pub fn at(position: f64, limit: u16) -> u16 {
    let (x, mark) = (position.clamp(0.0, 1.0), hundred(limit));
    if x >= 1.0 {
        return limit.max(100);
    }
    let percent = if x <= mark {
        x / mark * 100.0
    } else {
        100.0 + (x - mark) / (1.0 - mark) * f64::from(limit - 100)
    };
    let percent = percent.round() as u16;
    if limit > 100 && percent.abs_diff(100) <= SNAP {
        100
    } else {
        percent
    }
}

/// The levels in the tray's menu, loudest first.
pub fn levels(limit: u16) -> Vec<u16> {
    let mut levels = Vec::new();
    if limit > 100 {
        levels.push(limit);
    }
    levels.extend([500, 200, 150, 125].into_iter().filter(|l| *l < limit));
    levels.extend([100, 75, 50, 25, 10]);
    levels
}

/// Reads a percentage from a file people may edit. A damaged one counts as missing instead of
/// costing them the rest of the file, and one that is too large becomes the largest.
pub fn lenient<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<u16>, D::Error> {
    let number = match toml::Value::deserialize(deserializer)? {
        toml::Value::Integer(n) => n as f64,
        toml::Value::Float(n) => n,
        _ => return Ok(None),
    };
    Ok((number >= 0.0).then_some(number.round() as u16))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_boost_stays_with_the_person_it_was_chosen_for() {
        assert_eq!(start(Some(150), 40), 150);
        assert_eq!(start(Some(0), 40), 0);
        assert_eq!(start(None, 40), 40, "someone new: the last volume used");
        assert_eq!(start(None, 300), 100, "never boosted");
    }

    #[test]
    fn the_slider_goes_there_and_back() {
        for limit in [100, 150, 200, 1000] {
            for percent in 0..=limit {
                let back = at(position(percent, limit), limit);
                let snapped = limit > 100 && percent.abs_diff(100) <= SNAP;
                assert_eq!(back, if snapped { 100 } else { percent }, "up to {limit}");
            }
        }
        for limit in [100, 101, 102, 150, u16::MAX] {
            assert_eq!(at(0.0, limit), 0);
            assert_eq!(at(1.0, limit), limit, "the end is always the limit");
            assert_eq!(position(limit, limit), 1.0);
        }
    }

    #[test]
    fn a_high_limit_leaves_half_the_slider_for_turning_down() {
        assert_eq!(position(100, 100), 1.0);
        assert!((position(100, 150) - 2.0 / 3.0).abs() < 1e-9, "even");
        assert_eq!(position(100, 1000), 0.5);
        assert_eq!(position(50, 1000), 0.25);
    }

    #[test]
    fn the_tray_offers_levels_up_to_the_limit() {
        assert_eq!(levels(100), [100, 75, 50, 25, 10]);
        assert_eq!(levels(150), [150, 125, 100, 75, 50, 25, 10]);
        assert_eq!(levels(180)[..3], [180, 150, 125]);
        assert_eq!(levels(1000)[..5], [1000, 500, 200, 150, 125]);
    }
}
