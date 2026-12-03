use std::sync::mpsc;
use std::{
    sync::mpsc::TrySendError,
    thread,
    time::{Duration, Instant},
};

use crate::model::{Cmd, ProgressStatus};
use serde_json::{Value, json};
enum UserAction {
    Batchplay(String),
    Script(String),
    None,
}

impl remapme::UserActions for UserAction {
    fn namespaces() -> &'static [&'static str] {
        &["batchplay", "script"]
    }

    fn parse(namespace: &str, payload: &str) -> Option<Self> {
        Some(match namespace {
            "batchplay" => UserAction::Batchplay(payload.to_string()),
            "script" => UserAction::Script(payload.to_string()),
            _ => UserAction::None,
        })
    }
}

fn init_script_folder() -> Option<String> {
    let path = remapme::config_dir().map(|p| p.join("scripts"))?;
    let _ = std::fs::create_dir_all(&path).ok();
    Some(path.to_string_lossy().to_string())
}

pub fn spawn(cmd_tx: mpsc::SyncSender<Cmd>, ps_rx: mpsc::Receiver<bool>) {
    let cmd_tx = cmd_tx.clone();
    let cmd2_tx = cmd_tx.clone();

    std::thread::spawn(move || {
        while let Ok(ok) = ps_rx.recv() {
            eprintln!("connected : {}", ok);
            if ok {
                let config_path = init_script_folder();
                if let Some(p) = &config_path.clone() {
                    let f = std::path::Path::new(p).join("lib.js");
                    if let Ok(script) = std::fs::read_to_string(f) {
                        let script = json!({ "type": "scriptlib", "script": script});
                        send(script, &cmd2_tx);
                    }
                }
                break;
            }
        }
    });
    std::thread::spawn(|| {
        let config_path = init_script_folder();
        remapme::builder()
            .on_actions(move |action| match action {
                UserAction::Batchplay(payload) => {
                    if let Ok(_) = validate(&payload) {
                        batchplay(&payload, &cmd_tx);
                    };
                }
                UserAction::Script(payload) => {
                    println!("{config_path:?}");
                    if let Some(p) = &config_path {
                        println!("{p:?}");

                        let f = std::path::Path::new(p).join(payload);
                        println!("{f:?}");
                        if f.exists() {
                            if let Ok(script) = std::fs::read_to_string(f) {
                                let script = json!({ "type": "script", "script": script});
                                send(script, &cmd_tx);
                            }
                        }
                    }
                }
                _ => {}
            })
            .spawn();
    });
}

/// Validates a `batchplay:` argument at config-load time, so a typo is reported
/// when the config is read instead of silently doing nothing on a key press.
pub fn validate(cmd: &str) -> Result<(), String> {
    build(cmd).map(|_| ())
}

/// Executes a `batchplay:` action (the text after the prefix).
pub fn batchplay(cmd: &str, tx: &mpsc::SyncSender<Cmd>) {
    let message = match build(cmd) {
        Ok(v) => v,
        Err(e) => {
            remapme::tray_tip(&format!("batchplay: {e}"));
            return;
        }
    };
    send(message, tx);
}

/// The queue is only drained while Photoshop is connected, so never block the
/// key worker for long: a dropped step during a fast spin is better than a
/// frozen macro pad.
fn send(message: Value, tx: &mpsc::SyncSender<Cmd>) {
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
