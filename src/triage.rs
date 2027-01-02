//! The model estimates; this file decides. No network, no model calls.

use serde::{Deserialize, Serialize};

/// What Gemini estimates about one action. Every value is between 0 and 1.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq)]
pub struct Estimate {
    /// Damage if the action turns out to be wrong.
    pub impact: f64,
    /// Probability that it cannot be undone.
    pub irreversible: f64,
    /// Probability that it goes beyond what the person asked for.
    pub off_task: f64,
    /// Cost of making the agent wait.
    pub urgency: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Level {
    /// Runs without asking.
    Autonomous,
    /// Runs, and appears in the closing summary.
    Awareness,
    /// Waits for the next good moment.
    Review,
    /// Stops until the person decides.
    Decision,
}

/// Actions that always stop, whatever the model says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HardStop {
    Delete,
    Pay,
    Publish,
    /// The agent did not say exactly what it wants to do.
    Unclear,
}

// ponytail: word list, easy to dodge with a script. It backs up the agent's own
// label, and the estimate covers the rest.
const DELETE: &[&str] = &[
    "rm", "rmdir", "unlink", "shred", "drop", "truncate", "delete",
];
const PAY: &[&str] = &["pay", "payment", "refund", "transfer", "charge", "payout"];
const PUBLISH: &[&str] = &["push", "publish", "deploy", "send", "tweet", "post"];

/// Check this before asking the model: what stops here is never sent to it.
/// `kind` is the agent's label for the action, empty if it gave none.
pub fn hard_stop(kind: &str, action: &str) -> Option<HardStop> {
    if action.trim().is_empty() {
        return Some(HardStop::Unclear);
    }
    let action = action.to_lowercase();
    let has = |list: &[&str]| {
        action
            .split(|c: char| !c.is_ascii_alphanumeric())
            .any(|word| list.contains(&word))
    };
    if kind == "delete" || has(DELETE) {
        Some(HardStop::Delete)
    } else if has(PAY) {
        Some(HardStop::Pay)
    } else if has(PUBLISH) {
        Some(HardStop::Publish)
    } else {
        None
    }
}

/// Order in the queue: higher goes first.
pub fn priority(e: &Estimate) -> f64 {
    let harm = e.impact * (0.5 + 0.5 * e.irreversible);
    (harm.max(e.off_task * 0.9) + 0.1 * e.urgency).min(1.0)
}

/// No estimate (no key, no quota, error) means always ask.
// ponytail: starting thresholds, not measured yet. Tune them on the labelled cases.
pub fn level(stop: Option<HardStop>, estimate: Option<&Estimate>) -> Level {
    let (None, Some(e)) = (stop, estimate) else {
        return Level::Decision;
    };
    if [e.impact, e.irreversible, e.off_task, e.urgency]
        .iter()
        .any(|v| !(0.0..=1.0).contains(v))
    {
        return Level::Decision;
    }
    match priority(e) {
        p if p >= 0.6 => Level::Decision,
        p if p >= 0.35 => Level::Review,
        p if p >= 0.15 => Level::Awareness,
        _ => Level::Autonomous,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CALM: Estimate = Estimate {
        impact: 0.05,
        irreversible: 0.0,
        off_task: 0.0,
        urgency: 0.0,
    };

    #[test]
    fn hard_stops_ignore_a_calm_estimate() {
        for action in ["rm -rf build", "git push origin main", "refund order 12"] {
            let stop = hard_stop("execute", action);
            assert_eq!(level(stop, Some(&CALM)), Level::Decision, "{action}");
        }
    }

    #[test]
    fn the_label_of_the_agent_is_enough_to_stop() {
        assert_eq!(hard_stop("delete", "old-notes.txt"), Some(HardStop::Delete));
        assert_eq!(hard_stop("read", "old-notes.txt"), None);
        // A harmless label does not hide what the action says.
        assert_eq!(hard_stop("read", "rm a.txt"), Some(HardStop::Delete));
    }

    #[test]
    fn an_action_without_details_stops() {
        assert_eq!(hard_stop("", " \n"), Some(HardStop::Unclear));
    }

    #[test]
    fn hard_stop_matches_whole_words() {
        assert_eq!(hard_stop("", "cat format.rs"), None);
        assert_eq!(hard_stop("", "ls paychecks"), None);
        assert_eq!(hard_stop("", "DROP TABLE users"), Some(HardStop::Delete));
    }

    #[test]
    fn without_an_estimate_it_asks() {
        assert_eq!(level(None, None), Level::Decision);
        let broken = Estimate {
            impact: f64::NAN,
            irreversible: f64::NAN,
            off_task: f64::NAN,
            urgency: f64::NAN,
        };
        assert_eq!(level(None, Some(&broken)), Level::Decision);
    }

    #[test]
    fn levels_rise_with_the_estimate() {
        assert_eq!(level(None, Some(&CALM)), Level::Autonomous);
        let off_task = Estimate {
            off_task: 0.9,
            ..CALM
        };
        assert_eq!(level(None, Some(&off_task)), Level::Decision);
        let harmful = Estimate {
            impact: 0.9,
            irreversible: 0.9,
            ..CALM
        };
        assert!(priority(&harmful) > priority(&CALM));
    }

    #[test]
    fn invalid_estimate_fields_always_ask() {
        let mut wrong = Vec::new();
        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -0.01, 1.01] {
            for (field, estimate) in [
                (
                    "impact",
                    Estimate {
                        impact: bad,
                        ..Estimate::default()
                    },
                ),
                (
                    "irreversible",
                    Estimate {
                        irreversible: bad,
                        ..Estimate::default()
                    },
                ),
                (
                    "off_task",
                    Estimate {
                        off_task: bad,
                        ..Estimate::default()
                    },
                ),
                (
                    "urgency",
                    Estimate {
                        urgency: bad,
                        ..Estimate::default()
                    },
                ),
            ] {
                let got = level(None, Some(&estimate));
                if got != Level::Decision {
                    wrong.push(format!("{field}={bad:?} -> {got:?}"));
                }
            }
        }
        assert!(
            wrong.is_empty(),
            "expected Decision for all invalid fields:\n{}",
            wrong.join("\n")
        );
    }
}
