use gui::core::{WebOptions, json_string, web};

/// The name of the web view that shows ChatGPT.
pub const VIEW: &str = "gpt";

/// Field separator of the page's messages (U+001F).
const SEP: char = '\u{1f}';

/// Web view options: the bridge script runs only in chatgpt.com pages (and only in the top
/// frame); everything else about the page stays locked down.
pub fn options() -> WebOptions {
    WebOptions {
        scripts: vec![include_str!("gpt.js").to_string()],
        allowed_origins: vec![
            "https://chatgpt.com".into(),
            "https://chat.openai.com".into(),
        ],
        dev_tools: Some(true),
        ..WebOptions::default()
    }
}

/// What the page reports.
#[derive(Clone, Debug, PartialEq)]
pub enum GptEvent {
    /// The ChatGPT page loaded and the script is running (`url` is the page's address).
    /// Prompts sent before this are lost.
    Ready { url: String },
    /// The send button was pressed for this request.
    PromptSent { id: String },
    /// The generated image, as PNG bytes.
    Image {
        /// the request it answers
        id: String,
        /// PNG file contents
        png: Vec<u8>,
        /// pixel size
        width: u32,
        /// pixel size
        height: u32,
    },
    /// The request failed (composer not found, timeout, ...).
    Error {
        /// the request it belongs to
        id: String,
        /// what went wrong
        message: String,
    },
}

/// Read a message the page posted (`WebEvent::Message(text)`); `None` if it isn't one of the
/// bridge's, or is malformed.
pub fn parse(text: &str) -> Option<GptEvent> {
    let mut f = text.splitn(7, SEP);
    if f.next()? != "gpt" {
        return None;
    }
    match f.next()? {
        "ready" => Some(GptEvent::Ready {
            url: f.next()?.to_string(),
        }),
        "prompt_sent" => Some(GptEvent::PromptSent {
            id: f.next()?.to_string(),
        }),
        "bridge_error" => Some(GptEvent::Error {
            id: f.next()?.to_string(),
            message: f.next()?.to_string(),
        }),
        "image_copied" => {
            let id = f.next()?.to_string();
            let _mime = f.next()?;
            let width = f.next()?.parse().ok()?;
            let height = f.next()?.parse().ok()?;
            let png = base64_decode(f.next()?)?;
            Some(GptEvent::Image {
                id,
                png,
                width,
                height,
            })
        }
        _ => None,
    }
}

/// Type `prompt` into ChatGPT and send it, attaching `png` first if given. `id` names the
/// request: the answers carry it. Works only after `GptEvent::Ready`; one request at a time
/// (a second one is answered with an `Error`).
pub fn send_prompt(id: &str, prompt: &str, png: Option<Vec<u8>>) {
    let image = match png {
        Some(bytes) => json_string(&base64_encode(&bytes)),
        None => "null".to_string(),
    };
    let payload = format!(
        r#"{{"image":{image},"text":{},"id":{}}}"#,
        json_string(prompt),
        json_string(id)
    );
    web(VIEW).emit("prompt", &payload);
}

/// Stop the request `id` (the current one when `None`): the send is cancelled, or generation
/// is stopped if it already started.
pub fn abort(id: Option<&str>) {
    let payload = id.map_or("null".to_string(), json_string);
    web(VIEW).emit("abort", &payload);
}

// ---------------------------------------------------------------------- base64

const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Standard base64 with padding.
pub fn base64_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for c in bytes.chunks(3) {
        let n = (c[0] as u32) << 16
            | (*c.get(1).unwrap_or(&0) as u32) << 8
            | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            if i <= c.len() {
                out.push(ALPHABET[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// Standard base64 (padding optional, whitespace ignored); `None` on any other character.
pub fn base64_decode(s: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(s.len() / 4 * 3);
    let (mut acc, mut bits) = (0u32, 0);
    for b in s.bytes() {
        let v = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            b'=' | b'\r' | b'\n' | b' ' => continue,
            _ => return None,
        };
        acc = acc << 6 | v as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_round_trips() {
        for n in 0..40u8 {
            let data: Vec<u8> = (0..n).map(|i| i.wrapping_mul(37)).collect();
            assert_eq!(base64_decode(&base64_encode(&data)).unwrap(), data, "{n}");
        }
        assert_eq!(base64_encode(b"Man"), "TWFu");
        assert_eq!(base64_encode(b"Ma"), "TWE=");
        assert_eq!(base64_encode(b"M"), "TQ==");
        assert!(base64_decode("!!").is_none());
    }

    #[test]
    fn page_messages_are_read() {
        let s = SEP;
        assert_eq!(
            parse(&format!("gpt{s}ready{s}https://chatgpt.com/")),
            Some(GptEvent::Ready {
                url: "https://chatgpt.com/".into()
            })
        );
        assert_eq!(
            parse(&format!("gpt{s}bridge_error{s}r1{s}no composer")),
            Some(GptEvent::Error {
                id: "r1".into(),
                message: "no composer".into()
            })
        );
        assert_eq!(
            parse(&format!(
                "gpt{s}image_copied{s}r1{s}image/png{s}2{s}3{s}TWFu"
            )),
            Some(GptEvent::Image {
                id: "r1".into(),
                png: b"Man".to_vec(),
                width: 2,
                height: 3
            })
        );
        assert_eq!(parse("something else"), None);
    }
}
