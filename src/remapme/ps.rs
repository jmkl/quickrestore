//! Photoshop bridge for `batchplay:` actions.
//!
//! The remapper cannot talk to Photoshop directly, but the QuickRestore UXP
//! plugin already holds a WebSocket to this process. So a `batchplay:` action
//! is turned into a JSON message here and queued as `Cmd::SendText`; the plugin
//! runs it inside `core.executeAsModal` on the Photoshop side.
//!
//! Two forms are accepted after the `batchplay:` prefix:
//!
//! * `{...}` or `[{...}]` — raw batchPlay descriptor(s), executed as-is.
//! * `<channel>:<delta>` — read the selected adjustment layer, add `delta`,
//!   clamp it and write it back. Used by the knob bindings, because a knob only
//!   ever knows "one step up/down", never the current value.
//!
//! Channels: `hue`, `saturation` (`sat`), `lightness` (`light`) for a
//! Hue/Saturation layer; `cyanred`, `magentagreen`, `yellowblue` (`cyan`,
//! `magenta`, `yellow`) for a Color Balance layer; `exposure` (`ev`), `offset`,
//! `gamma` for an Exposure layer. Color Balance channels may end in `@shadows`
//! or `@highlights`; the default is midtones.
//!
//! Exposure channels move by a fraction per step (0.05 EV, 0.005 offset, 0.05
//! gamma), not by the whole delta; that mapping lives in the plugin.

use std::{
    sync::{
        OnceLock,
        mpsc::{SyncSender, TrySendError},
    },
    thread,
    time::{Duration, Instant},
};

use serde_json::{Value, json};

use crate::model::Cmd;

static TX: OnceLock<SyncSender<Cmd>> = OnceLock::new();

/// Called once from `spawn` with the channel the server task reads from.
pub fn init(tx: SyncSender<Cmd>) {
    let _ = TX.set(tx);
}

/// Validates a `batchplay:` argument at config-load time, so a typo is reported
/// when the config is read instead of silently doing nothing on a key press.
pub fn validate(cmd: &str) -> Result<(), String> {
    build(cmd).map(|_| ())
}

/// Executes a `batchplay:` action (the text after the prefix).
pub fn batchplay(cmd: &str) {
    let message = match build(cmd) {
        Ok(v) => v,
        Err(e) => {
            crate::remapme::menu::tray_tip(&format!("batchplay: {e}"));
            return;
        }
    };
    send(message);
}

/// The queue is only drained while Photoshop is connected, so never block the
/// key worker for long: a dropped step during a fast spin is better than a
/// frozen macro pad.
fn send(message: Value) {
    let Some(tx) = TX.get() else {
        return;
    };
    let text = message.to_string();
    let deadline = Instant::now() + Duration::from_millis(200);
    loop {
        match tx.try_send(Cmd::SendText(text.clone())) {
            Ok(()) => return,
            Err(TrySendError::Full(_)) if Instant::now() < deadline => {
                thread::sleep(Duration::from_millis(2));
            }
            Err(_) => return,
        }
    }
}

fn build(cmd: &str) -> Result<Value, String> {
    let t = cmd.trim();
    if t.is_empty() {
        return Err("expected a batchPlay command".into());
    }

    // Raw action descriptor(s): hand them to `action.batchPlay` untouched.
    if t.starts_with('{') || t.starts_with('[') {
        let v: Value =
            serde_json::from_str(t).map_err(|e| format!("invalid batchPlay JSON: {e}"))?;
        let commands = match v {
            Value::Array(a) => Value::Array(a),
            other => json!([other]),
        };
        return Ok(json!({ "type": "batchplay", "commands": commands }));
    }

    // `channel:delta[@range]`
    let (channel, rest) = t
        .split_once(':')
        .ok_or("expected `batchplay:<channel>:<delta>` or a JSON descriptor")?;
    let (delta, range) = match rest.split_once('@') {
        Some((d, r)) => (d, Some(r)),
        None => (rest, None),
    };
    let channel =
        channel_name(channel).ok_or_else(|| format!("unknown channel `{}`", channel.trim()))?;
    let delta: i32 = delta
        .trim()
        .parse()
        .map_err(|_| format!("delta must be a whole number, got `{}`", delta.trim()))?;

    let mut msg = json!({ "type": "adjust", "channel": channel, "delta": delta });
    if let Some(r) = range {
        let r = range_name(r)?;
        if !matches!(channel, "cyanred" | "magentagreen" | "yellowblue") {
            return Err(format!("`@{r}` only applies to color balance channels"));
        }
        msg["range"] = json!(r);
    }
    Ok(msg)
}

/// Lower-cased, separator-free channel name understood by the plugin.
fn channel_name(name: &str) -> Option<&'static str> {
    let key: String = name
        .chars()
        .filter(|c| !matches!(c, '_' | '-' | ' '))
        .collect::<String>()
        .to_ascii_lowercase();
    Some(match key.as_str() {
        "hue" => "hue",
        "saturation" | "sat" => "saturation",
        "lightness" | "light" | "brightness" => "lightness",
        "cyanred" | "cyan" | "red" => "cyanred",
        "magentagreen" | "magenta" | "green" => "magentagreen",
        "yellowblue" | "yellow" | "blue" => "yellowblue",
        "exposure" | "ev" => "exposure",
        "offset" => "offset",
        "gamma" | "gammacorrection" => "gamma",
        _ => return None,
    })
}

fn range_name(range: &str) -> Result<&'static str, String> {
    Ok(match range.trim().to_ascii_lowercase().as_str() {
        "shadow" | "shadows" => "shadows",
        "midtone" | "midtones" | "mid" => "midtones",
        "highlight" | "highlights" | "high" => "highlights",
        other => return Err(format!("unknown tonal range `{other}`")),
    })
}

#[cfg(test)]
mod tests {
    use super::build;
    use serde_json::json;

    #[test]
    fn knob_steps_round_trip() {
        assert_eq!(
            build("hue:-1").unwrap(),
            json!({ "type": "adjust", "channel": "hue", "delta": -1 })
        );
        assert_eq!(
            build("Light_ness:+1").unwrap(),
            json!({ "type": "adjust", "channel": "lightness", "delta": 1 })
        );
        assert_eq!(
            build("magenta:1@highlights").unwrap(),
            json!({ "type": "adjust", "channel": "magentagreen", "delta": 1, "range": "highlights" })
        );
        assert_eq!(
            build("EV:-2").unwrap(),
            json!({ "type": "adjust", "channel": "exposure", "delta": -2 })
        );
        assert_eq!(
            build("gamma_correction:+1").unwrap(),
            json!({ "type": "adjust", "channel": "gamma", "delta": 1 })
        );
    }

    #[test]
    fn raw_descriptor_is_wrapped_as_a_list() {
        let msg = build(r#"{"_obj":"copyMerged"}"#).unwrap();
        assert_eq!(msg["type"], "batchplay");
        assert_eq!(msg["commands"], json!([{ "_obj": "copyMerged" }]));
    }

    #[test]
    fn bad_commands_are_rejected() {
        assert!(build("").is_err());
        assert!(build("hue").is_err());
        assert!(build("hue:up").is_err());
        assert!(build("opacity:-1").is_err());
        assert!(build("hue:1@shadows").is_err());
        assert!(build(r#"{"_obj": }"#).is_err());
    }
}
