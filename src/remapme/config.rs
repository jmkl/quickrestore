//! TOML config -> profiles -> layers -> bindings.

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::Arc,
};

use crate::remapme::ps;
use crate::remapme::send::{self, Step};

pub const BASE: usize = 0;
/// Layers are numbered 0..=15: 0 is base, 1..=15 are `M1`..`M15`.
pub const LAYER_COUNT: usize = 16;
pub const MAX_LAYER: u8 = LAYER_COUNT as u8 - 1;

pub fn layer_name(n: u8) -> String {
    if n == 0 { "base".to_string() } else { format!("M{n}") }
}

pub enum Action {
    None,
    Send(Vec<Step>),
    Sound(PathBuf),
    Run(String),
    BatchPlay(String),
    /// MO(n): layer n is active while the key is held (QMK's momentary layer)
    Mo(u8),
    /// latch the active layer: base -> M1 -> M2 -> base
    CycleLayer,
    /// force a latched layer, 0..=15 (0 drops back to base)
    SetLayer(u8),
    Reload,
    TogglePause,
}

pub struct Binding {
    pub label: String,
    pub action: Action,
    pub repeat: bool,
}

/// index = layer number (0 base, 1..=15 `M1`..`M15`)
pub struct Profile {
    pub layers: Vec<HashMap<u32, Arc<Binding>>>,
}

impl Default for Profile {
    fn default() -> Self {
        Profile {
            layers: (0..LAYER_COUNT).map(|_| HashMap::new()).collect(),
        }
    }
}

/// Where the overlay is placed. Named positions are relative to the monitor work area;
/// `Exact` is a raw screen coordinate in physical pixels.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum OverlayPos {
    TopLeft,
    TopCenter,
    TopRight,
    CenterLeft,
    Center,
    CenterRight,
    BottomLeft,
    BottomCenter,
    BottomRight,
    Exact(i32, i32),
}

fn parse_pos(s: &str) -> Option<OverlayPos> {
    let t = s.trim().to_ascii_lowercase();
    if let Some((x, y)) = t.split_once(':') {
        return Some(OverlayPos::Exact(
            x.trim().parse().ok()?,
            y.trim().parse().ok()?,
        ));
    }
    Some(match t.replace('_', "-").as_str() {
        "top-left" => OverlayPos::TopLeft,
        "top-center" | "top" | "center-top" => OverlayPos::TopCenter,
        "top-right" => OverlayPos::TopRight,
        "center-left" | "left" | "middle-left" => OverlayPos::CenterLeft,
        "center" | "middle" => OverlayPos::Center,
        "center-right" | "right" | "middle-right" => OverlayPos::CenterRight,
        "bottom-left" => OverlayPos::BottomLeft,
        "bottom-center" | "bottom" | "center-bottom" => OverlayPos::BottomCenter,
        "bottom-right" => OverlayPos::BottomRight,
        _ => return None,
    })
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum OverlayMode {
    Off,
    /// visible while a mod key is held (+ short linger)
    Hold,
    /// like Hold, and also flashes after every action
    Flash,
    Always,
}

pub struct Config {
    pub overlay: OverlayMode,
    pub overlay_opacity: u8,
    pub overlay_acrylic: bool,
    pub overlay_tint: (u8, u8, u8),
    pub overlay_hide_ms: u32,
    pub overlay_width: i32,
    pub overlay_height: i32,
    pub overlay_pos: OverlayPos,
    /// keys that switch a layer on while held, from `[settings]` (`mod1`, `m5`, ...)
    pub mo_keys: HashMap<u32, u8>,
    pub inherit_default: bool,
    /// a key missing from the active layer falls through to the layers below it,
    /// then to base (off = only the top-most active layer is consulted)
    pub inherit_layers: bool,
    /// keys are lower-cased exe names, plus "default"
    pub profiles: HashMap<String, Profile>,
}

impl Config {
    /// Active layers, highest first. QMK works the same way: hold two MO keys
    /// and the higher-numbered layer answers first, then the lower one.
    pub fn chain(&self, layers: u16) -> Vec<usize> {
        let mut chain: Vec<usize> = (0..LAYER_COUNT)
            .rev()
            .filter(|l| layers & (1 << l) != 0)
            .collect();
        if self.inherit_layers || chain.is_empty() {
            if chain.last() != Some(&BASE) {
                chain.push(BASE);
            }
        }
        chain
    }

    /// Resolution order: for each layer in the chain, app profile first, then [default].
    /// e.g. vivaldi.exe holding M1:  vivaldi.M1 -> default.M1 -> vivaldi.base -> default.base
    pub fn lookup(&self, exe: Option<&str>, layers: u16, vk: u32) -> Option<Arc<Binding>> {
        let app = exe.and_then(|e| self.profiles.get(e));
        let def = self.profiles.get("default");

        for l in self.chain(layers) {
            if let Some(b) = app.and_then(|p| p.layers[l].get(&vk)) {
                return Some(b.clone());
            }
            if app.is_none() || self.inherit_default {
                if let Some(b) = def.and_then(|p| p.layers[l].get(&vk)) {
                    return Some(b.clone());
                }
            }
        }
        None
    }
}

/// Reads `path` and everything it pulls in with `include = ["..."]`, then
/// converts the merged document. Included files are merged table by table, so
/// an `["app.exe".M1]` in an included file and an `["app.exe"]` in this one end
/// up in the same profile; the file doing the including wins on clashes.
pub fn load(path: &Path) -> Result<Config, String> {
    let doc = read_document(path, &mut Vec::new())?;
    let dir = path.parent().unwrap_or(Path::new("."));

    let mut errs: Vec<String> = Vec::new();
    let mut cfg = Config {
        overlay: OverlayMode::Hold,
        overlay_opacity: 225,
        overlay_acrylic: true,
        overlay_tint: (22, 22, 26),
        overlay_hide_ms: 1200,
        overlay_width: 664,
        overlay_height: 274,
        overlay_pos: OverlayPos::BottomRight,
        mo_keys: HashMap::new(),
        inherit_default: true,
        inherit_layers: true,
        profiles: HashMap::new(),
    };

    for (name, val) in &doc {
        let Some(table) = val.as_table() else {
            errs.push(format!("`{name}` must be a table"));
            continue;
        };

        if name == "settings" {
            for (k, v) in table {
                // mod1 = "F24", m5 = "F20", ... -> that key is MO(n) while held
                if let Some(n) = table_layer(k) {
                    match v.as_str() {
                        Some(s) => match send::key_vk(s) {
                            Some((vk, _)) if n > 0 => {
                                cfg.mo_keys.insert(vk as u32, n);
                            }
                            Some(_) => errs.push(format!(
                                "[settings] {k}: 0 is the base layer, use 1..={MAX_LAYER}"
                            )),
                            None => errs.push(format!("[settings] {k}: unknown key `{s}`")),
                        },
                        None => errs.push(format!("[settings] {k}: expected a key name")),
                    }
                    continue;
                }
                match (k.as_str(), v) {
                    ("overlay", toml::Value::String(s)) => {
                        cfg.overlay = match s.to_ascii_lowercase().as_str() {
                            "off" => OverlayMode::Off,
                            "hold" => OverlayMode::Hold,
                            "flash" => OverlayMode::Flash,
                            "always" => OverlayMode::Always,
                            o => {
                                errs.push(format!("[settings] overlay: unknown mode `{o}`"));
                                cfg.overlay
                            }
                        }
                    }
                    ("overlay_opacity", toml::Value::Integer(n)) => {
                        cfg.overlay_opacity = (*n).clamp(30, 255) as u8
                    }
                    ("overlay_acrylic", toml::Value::Boolean(b)) => cfg.overlay_acrylic = *b,
                    ("overlay_tint", toml::Value::String(t)) => match parse_hex(t) {
                        Some(c) => cfg.overlay_tint = c,
                        None => errs.push(format!(
                            "[settings] overlay_tint: expected \"#rrggbb\", got `{t}`"
                        )),
                    },
                    ("overlay_hide_ms", toml::Value::Integer(n)) => {
                        cfg.overlay_hide_ms = (*n).clamp(0, 60_000) as u32
                    }
                    ("overlay_width", toml::Value::Integer(n)) => {
                        cfg.overlay_width = (*n).clamp(240, 4000) as i32
                    }
                    ("overlay_height", toml::Value::Integer(n)) => {
                        cfg.overlay_height = (*n).clamp(120, 2000) as i32
                    }
                    ("overlay_pos", toml::Value::String(s)) => match parse_pos(s) {
                        Some(p) => cfg.overlay_pos = p,
                        None => errs.push(format!(
                            "[settings] overlay_pos: expected top-left, top-center, top-right, \
                             center-left, center, center-right, bottom-left, bottom-center, \
                             bottom-right or \"x:y\", got `{s}`"
                        )),
                    },
                    ("mod_tap", _) => {} // removed feature; ignored so old configs still load
                    ("include", _) => errs.push(
                        "[settings] include: put `include = [\"file.toml\"]` at the top level, \
                         outside any table"
                            .into(),
                    ),
                    ("inherit_default", toml::Value::Boolean(b)) => cfg.inherit_default = *b,
                    ("inherit_layers", toml::Value::Boolean(b)) => cfg.inherit_layers = *b,
                    _ => errs.push(format!("[settings] unknown or invalid option `{k}`")),
                }
            }
            continue;
        }

        let mut prof = Profile::default();
        for (k, v) in table {
            let layer = table_layer(k);
            match layer {
                Some(l) => {
                    let Some(lt) = v.as_table() else {
                        errs.push(format!("[{name}] `{k}` must be a table"));
                        continue;
                    };
                    for (k2, v2) in lt {
                        add(&mut prof, l as usize, &format!("{name}.{k}"), k2, v2, dir, &mut errs);
                    }
                }
                None => add(&mut prof, BASE, name, k, v, dir, &mut errs),
            }
        }
        cfg.profiles.insert(name.to_ascii_lowercase(), prof);
    }

    if errs.is_empty() {
        Ok(cfg)
    } else {
        Err(errs.join("\n"))
    }
}

/// `include = ["apps/photoshop.toml"]` pulls other files in, relative to the
/// file that lists them. Nested includes work; a loop is an error.
fn read_document(path: &Path, stack: &mut Vec<PathBuf>) -> Result<toml::Table, String> {
    let key = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    if stack.contains(&key) {
        return Err(format!("{}: included twice (include loop)", path.display()));
    }
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut doc: toml::Table = text
        .parse()
        .map_err(|e| format!("{}: {e}", path.display()))?;
    let dir = path.parent().unwrap_or(Path::new(".")).to_path_buf();

    let mut includes: Vec<PathBuf> = Vec::new();
    match doc.remove("include") {
        None => {}
        Some(toml::Value::Array(items)) => {
            for item in items {
                match item {
                    toml::Value::String(s) => {
                        let p = Path::new(&s);
                        includes.push(if p.is_absolute() { p.to_path_buf() } else { dir.join(p) });
                    }
                    other => {
                        return Err(format!(
                            "{}: include entries must be strings, found {other}",
                            path.display()
                        ));
                    }
                }
            }
        }
        Some(other) => {
            return Err(format!(
                "{}: `include` must be an array of file names, found {other}",
                path.display()
            ));
        }
    }

    stack.push(key);
    let mut merged = toml::Table::new();
    for inc in includes {
        let inc_doc = read_document(&inc, stack)?;
        merge(&mut merged, inc_doc);
    }
    stack.pop();

    merge(&mut merged, doc); // this file overrides what it included
    Ok(merged)
}

/// Table values merge key by key (both sides are the same profile); anything
/// else is replaced by the overriding file.
fn merge(base: &mut toml::Table, over: toml::Table) {
    for (k, v) in over {
        match (base.get_mut(&k), v) {
            (Some(toml::Value::Table(b)), toml::Value::Table(o)) => merge(b, o),
            (_, v) => {
                base.insert(k, v);
            }
        }
    }
}

fn add(
    prof: &mut Profile,
    layer: usize,
    ctx: &str,
    key: &str,
    v: &toml::Value,
    dir: &Path,
    errs: &mut Vec<String>,
) {
    let Some((vk, _)) = send::key_vk(key) else {
        errs.push(format!("[{ctx}] unknown key `{key}`"));
        return;
    };
    match parse_binding(v, dir) {
        Ok(b) => {
            prof.layers[layer].insert(vk as u32, Arc::new(b));
        }
        Err(e) => errs.push(format!("[{ctx}] {key}: {e}")),
    }
}

fn parse_binding(v: &toml::Value, dir: &Path) -> Result<Binding, String> {
    match v {
        toml::Value::String(s) => {
            let (label, act) = s.split_once('|').unwrap_or(("", s));
            Ok(Binding {
                label: label.trim().to_string(),
                action: parse_action(act, dir)?,
                repeat: false,
            })
        }
        toml::Value::Table(t) => {
            let get = |a: &str, b: &str| {
                t.get(a)
                    .or_else(|| t.get(b))
                    .and_then(|x| x.as_str())
                    .unwrap_or("")
            };
            Ok(Binding {
                label: get("label", "detail").to_string(),
                action: parse_action(get("action", "cmd"), dir)?,
                repeat: t.get("repeat").and_then(|x| x.as_bool()).unwrap_or(false),
            })
        }
        _ => Err("expected a string or an inline table".into()),
    }
}

fn strip_ci<'a>(s: &'a str, prefix: &str) -> Option<&'a str> {
    s.get(..prefix.len())
        .filter(|h| h.eq_ignore_ascii_case(prefix))
        .map(|_| &s[prefix.len()..])
}

fn parse_action(s: &str, dir: &Path) -> Result<Action, String> {
    let t = s.trim();
    if t.is_empty() || t.eq_ignore_ascii_case("none") {
        return Ok(Action::None);
    }
    if let Some(r) = strip_ci(t, "sound:") {
        let p = Path::new(r.trim());
        return Ok(Action::Sound(if p.is_absolute() {
            p.to_path_buf()
        } else {
            dir.join(p)
        }));
    }
    if let Some(r) = strip_ci(t, "run:") {
        return Ok(Action::Run(r.trim().to_string()));
    }
    if let Some(r) = strip_ci(t, "batchplay:") {
        ps::validate(r)?;
        return Ok(Action::BatchPlay(r.trim().to_string()));
    }
    if let Some(r) = strip_ci(t, "call:") {
        return match r.trim().to_ascii_lowercase().as_str() {
            "cycleapp+" => Ok(Action::Send(send::parse("!{Tab}")?)),
            "cycleapp-" => Ok(Action::Send(send::parse("!+{Tab}")?)),
            "layer" | "cyclelayer" => Ok(Action::CycleLayer),
            "reload" => Ok(Action::Reload),
            "pause" => Ok(Action::TogglePause),
            // call:mo3 / call:m3 = MO(3) while held, call:layer3 = force layer 3
            other => {
                if let Some(n) = mo_number(other) {
                    Ok(Action::Mo(n))
                } else {
                    match layer_index(other) {
                        Some(n) => Ok(Action::SetLayer(n)),
                        None => Err(format!("unknown call:{other}")),
                    }
                }
            }
        };
    }
    // `MO(1)` / `M(1)` written straight into a binding, like QMK.
    if let Some(n) = mo_action(t) {
        return Ok(Action::Mo(n));
    }
    Ok(Action::Send(send::parse(t)?))
}

/// QMK's momentary layer in a binding: `MO(1)`, `MO1`, `M(3)`, `m (2)`.
/// A bare `M1` is left alone (still types `m1`), so use `call:mo1` or `MO1`.
fn mo_action(t: &str) -> Option<u8> {
    let lower: String = t.trim().to_ascii_lowercase();
    if let Some(n) = number_after(&lower, "mo") {
        return (n > 0).then_some(n);
    }
    let rest = lower.strip_prefix('m')?;
    if !rest.trim_start().starts_with('(') {
        return None;
    }
    number_after(&lower, "m").filter(|n| *n > 0)
}

/// `layer0`, `layer(1)`, `layer=2` -> Some(index) for `call:layer<n>`
fn layer_index(call: &str) -> Option<u8> {
    number_after(call, "layer")
}

/// `mo3`, `mo(3)`, `m5` -> Some(index) for `call:mo<n>`
fn mo_number(call: &str) -> Option<u8> {
    number_after(call, "mo").or_else(|| number_after(call, "m"))
}

fn number_after(s: &str, prefix: &str) -> Option<u8> {
    let rest = s.strip_prefix(prefix)?;
    let n: u8 = rest
        .trim()
        .trim_start_matches(['(', '[', '='])
        .trim_end_matches([')', ']'])
        .parse()
        .ok()?;
    (n <= MAX_LAYER).then_some(n)
}

/// Layer table name: `M1`, `m1`, `mod12` -> Some(index). Used both for the
/// `["app".M5]` table headers and for `[settings] mod1 = "F24"`.
fn table_layer(name: &str) -> Option<u8> {
    let lower = name.trim().to_ascii_lowercase();
    number_after(&lower, "mod").or_else(|| number_after(&lower, "m"))
}

#[cfg(test)]
mod tests {
    use super::{layer_index, mo_action, mo_number, table_layer};

    /// The bundled config is copied out on first run, so it must parse.
    #[test]
    fn shipped_config_loads() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("config.toml");
        if let Err(e) = super::load(&path) {
            panic!("{}: {e}", path.display());
        }
    }

    #[test]
    fn layer_calls_force_an_index() {
        assert_eq!(layer_index("layer0"), Some(0));
        assert_eq!(layer_index("layer(1)"), Some(1));
        assert_eq!(layer_index("layer=2"), Some(2));
        assert_eq!(layer_index("layer12"), Some(12));
        assert_eq!(layer_index("layer16"), None);
        assert_eq!(layer_index("layers"), None);
        assert_eq!(layer_index("layer"), None);
    }

    #[test]
    fn mo_calls_hold_a_layer() {
        assert_eq!(mo_number("mo0"), Some(0));
        assert_eq!(mo_number("mo3"), Some(3));
        assert_eq!(mo_number("mo(5)"), Some(5));
        assert_eq!(mo_number("m5"), Some(5));
        assert_eq!(mo_number("mo16"), None);
        assert_eq!(mo_number("mod1"), None);
    }

    #[test]
    fn mo_syntax_in_a_binding() {
        assert_eq!(mo_action("MO(1)"), Some(1));
        assert_eq!(mo_action("mo(3)"), Some(3));
        assert_eq!(mo_action("MO2"), Some(2));
        assert_eq!(mo_action("M(3)"), Some(3));
        assert_eq!(mo_action("m (15)"), Some(15));
        assert_eq!(mo_action("MO(0)"), None);
        assert_eq!(mo_action("MO(16)"), None);
        assert_eq!(mo_action("m5"), None); // still a send string, not MO(5)
        assert_eq!(mo_action("Move"), None);
    }

    /// F13 opens M1, and inside M1 F14 opens M2 on top of it — QMK stacking:
    /// the highest layer answers first, lower ones fill in the gaps.
    #[test]
    fn nested_layers_resolve_highest_first() {
        use crate::remapme::config::Action;
        use crate::remapme::state::layer_bit;

        let text = "[default]\nF13 = \"M1|MO(1)\"\nF15 = \"B|b\"\n\
                    [default.M1]\nF14 = \"M2|MO(2)\"\nF15 = \"A|a\"\n";
        let path = std::env::temp_dir().join("remapme-nested-layers.toml");
        std::fs::write(&path, text).unwrap();
        let cfg = super::load(&path).unwrap();
        let _ = std::fs::remove_file(&path);

        let (f13, f14, f15) = (0x7Cu32, 0x7Du32, 0x7Eu32);
        let m1 = layer_bit(1);
        let m12 = m1 | layer_bit(2);
        let label = |layers: u16, vk: u32| {
            cfg.lookup(None, layers, vk).map(|b| match &b.action {
                Action::Mo(n) => format!("mo{n}"),
                _ => b.label.clone(),
            })
        };

        assert_eq!(cfg.chain(m12), vec![2, 1, 0]);
        assert_eq!(label(0, f13).as_deref(), Some("mo1"));
        assert_eq!(label(0, f14), None);
        assert_eq!(label(m1, f14).as_deref(), Some("mo2"));
        // M2 does not bind F15, so the held M1 still answers
        assert_eq!(label(m12, f15).as_deref(), Some("A"));
        assert_eq!(label(m1, f15).as_deref(), Some("A"));
        assert_eq!(label(0, f15).as_deref(), Some("B"));
    }

    #[test]
    fn included_files_merge_into_profiles() {
        use crate::remapme::state::layer_bit;

        let dir = std::env::temp_dir().join("remapme-include-test");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("apps")).unwrap();
        std::fs::write(
            dir.join("apps/photoshop.toml"),
            "[\"photoshop.exe\"]\nF13 = \"A|a\"\n[\"photoshop.exe\".M1]\nF14 = \"B|b\"\n",
        )
        .unwrap();
        std::fs::write(
            dir.join("main.toml"),
            "include = [\"apps/photoshop.toml\"]\n[\"photoshop.exe\"]\nF13 = \"C|c\"\nF15 = \"E|e\"\n",
        )
        .unwrap();

        let cfg = super::load(&dir.join("main.toml")).unwrap();
        let label = |layers: u16, vk: u32| {
            cfg.lookup(Some("photoshop.exe"), layers, vk)
                .map(|b| b.label.clone())
        };
        // the including file wins, the included M1 table is still there
        assert_eq!(label(0, 0x7C).as_deref(), Some("C"));
        assert_eq!(label(0, 0x7E).as_deref(), Some("E"));
        assert_eq!(label(layer_bit(1), 0x7D).as_deref(), Some("B"));

        // include loop is reported, not followed
        std::fs::write(dir.join("a.toml"), "include = [\"b.toml\"]\n").unwrap();
        std::fs::write(dir.join("b.toml"), "include = [\"a.toml\"]\n").unwrap();
        match super::load(&dir.join("a.toml")) {
            Ok(_) => panic!("an include loop must be an error"),
            Err(err) => assert!(err.contains("include loop"), "{err}"),
        }

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn tables_name_their_layer() {
        assert_eq!(table_layer("M1"), Some(1));
        assert_eq!(table_layer("m5"), Some(5));
        assert_eq!(table_layer("mod2"), Some(2));
        assert_eq!(table_layer("mod12"), Some(12));
        assert_eq!(table_layer("mod_tap"), None);
        assert_eq!(table_layer("photoshop.exe"), None);
    }
}

fn parse_hex(s: &str) -> Option<(u8, u8, u8)> {
    let h = s.trim().trim_start_matches('#');
    if h.len() != 6 || !h.is_ascii() {
        return None;
    }
    Some((
        u8::from_str_radix(&h[0..2], 16).ok()?,
        u8::from_str_radix(&h[2..4], 16).ok()?,
        u8::from_str_radix(&h[4..6], 16).ok()?,
    ))
}
