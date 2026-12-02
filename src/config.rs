use std::{
    fs,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

/// One JSON file holds every user-editable setting: model path, pipeline
/// choices and saved prompts. It lives in the roaming app-data folder so it is
/// easy to find and edit (`%APPDATA%\QuickRestore\config.json`).
const CONFIG_FILE: &str = "config.json";
/// Previous locations, migrated on first launch.
const LEGACY_CONFIG_FILE: &str = "quickstore_config.json";
const LEGACY_MODEL_FILE: &str = "quickrestore.json";
const DEFAULT_MODEL_ROOT: &str = "E:\\_CODE\\rust\\rembg\\models";

/// Which model runs the face-restore stage.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum FaceRestoreModel {
    #[default]
    Gfpgan,
    Gpen,
}

impl FaceRestoreModel {
    pub const ALL: [Self; 2] = [Self::Gfpgan, Self::Gpen];

    pub fn label(self) -> &'static str {
        match self {
            Self::Gfpgan => "GFPGAN v1.4",
            Self::Gpen => "GPEN-BFR-512",
        }
    }
}

/// Which model removes the background at the end of the pipeline.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum BackgroundRemovalModel {
    #[default]
    Rmbg,
    Birefnet,
}

impl BackgroundRemovalModel {
    pub const ALL: [Self; 2] = [Self::Rmbg, Self::Birefnet];

    pub fn label(self) -> &'static str {
        match self {
            Self::Rmbg => "RMBG 1.4",
            Self::Birefnet => "BiRefNet",
        }
    }
}

/// Which model runs the "Select Subject" stage (compnode-mask subject_onnx).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum SubjectModel {
    #[default]
    U2Net,
    Silueta,
    IsNet,
}

impl SubjectModel {
    pub const ALL: [Self; 3] = [Self::U2Net, Self::Silueta, Self::IsNet];

    pub fn label(self) -> &'static str {
        match self {
            Self::U2Net => "U²-Net (320)",
            Self::Silueta => "Silueta (320)",
            Self::IsNet => "IS-Net (1024)",
        }
    }

    /// The ONNX preset used by [`compnode_mask::subject_onnx::Preset`].
    pub fn preset(self) -> compnode_mask::subject_onnx::Preset {
        match self {
            Self::U2Net | Self::Silueta => compnode_mask::subject_onnx::Preset::U2Net,
            Self::IsNet => compnode_mask::subject_onnx::Preset::IsNet,
        }
    }

    /// Model file name inside the model root directory.
    pub fn model_file(self) -> &'static str {
        match self {
            Self::U2Net => "u2net.onnx",
            Self::Silueta => "silueta.onnx",
            Self::IsNet => "isnet-general-use.onnx",
        }
    }
}

/// Snapshot of the settings that control the server pipeline.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OperationOptions {
    pub face_restore: FaceRestoreModel,
    pub background_removal: BackgroundRemovalModel,
    pub upscale: bool,
    pub subject_model: SubjectModel,
}

impl Default for OperationOptions {
    fn default() -> Self {
        Self {
            face_restore: FaceRestoreModel::default(),
            background_removal: BackgroundRemovalModel::default(),
            upscale: true,
            subject_model: SubjectModel::default(),
        }
    }
}

fn default_upscale() -> bool {
    true
}

fn default_model_root() -> String {
    DEFAULT_MODEL_ROOT.to_string()
}

/// Everything persisted for the user. Missing keys fall back to defaults, so
/// old or hand-edited files keep working.
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct ConfigItem {
    pub model_root: String,
    pub prompts: Vec<String>,
    pub face_restore: FaceRestoreModel,
    pub background_removal: BackgroundRemovalModel,
    pub subject_model: SubjectModel,
    pub upscale: bool,
}

impl Default for ConfigItem {
    fn default() -> Self {
        Self {
            model_root: default_model_root(),
            prompts: Vec::new(),
            face_restore: FaceRestoreModel::default(),
            background_removal: BackgroundRemovalModel::default(),
            subject_model: SubjectModel::default(),
            upscale: default_upscale(),
        }
    }
}

impl ConfigItem {
    pub fn get(&self) -> &Vec<String> {
        &self.prompts
    }
    pub fn model_root(&self) -> &str {
        &self.model_root
    }
    pub fn face_restore(&self) -> FaceRestoreModel {
        self.face_restore
    }
    pub fn background_removal(&self) -> BackgroundRemovalModel {
        self.background_removal
    }
    pub fn subject_model(&self) -> SubjectModel {
        self.subject_model
    }
    pub fn upscale(&self) -> bool {
        self.upscale
    }
}

pub struct Config {
    item: ConfigItem,
    path: PathBuf,
}

impl Config {
    pub fn new() -> Self {
        let path = Config::config_path();
        let item = match fs::read_to_string(&path) {
            Ok(text) => match serde_json::from_str::<ConfigItem>(&text) {
                Ok(item) => item,
                Err(e) => {
                    // Keep the user's file intact; writing defaults over a typo
                    // would destroy their settings.
                    eprintln!("config parse failed ({}): {e}", path.display());
                    ConfigItem::default()
                }
            },
            Err(_) => Config::migrate_legacy().unwrap_or_default(),
        };

        let mut config = Self { item, path };
        if !config.path.exists() {
            config.save_logged();
        }
        config
    }

    /// `%APPDATA%\QuickRestore\config.json`, with sensible fallbacks.
    pub fn config_path() -> PathBuf {
        Config::config_dir().join(CONFIG_FILE)
    }

    pub fn config_dir() -> PathBuf {
        let base = std::env::var("APPDATA")
            .or_else(|_| std::env::var("LOCALAPPDATA"))
            .map(PathBuf::from)
            .unwrap_or_else(|_| std::env::temp_dir());
        let dir = base.join("QuickRestore");
        let _ = fs::create_dir_all(&dir);
        dir
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn load(&self) -> &ConfigItem {
        &self.item
    }

    pub fn model_root(&self) -> &str {
        self.item.model_root()
    }

    pub fn options(&self) -> OperationOptions {
        OperationOptions {
            face_restore: self.item.face_restore,
            background_removal: self.item.background_removal,
            upscale: self.item.upscale,
            subject_model: self.item.subject_model,
        }
    }

    /// Replaces the model directory and persists it.
    pub fn set_model_root(&mut self, root: String) {
        if self.item.model_root != root {
            self.item.model_root = root;
            self.save_logged();
        }
    }

    pub fn set_face_restore(&mut self, model: FaceRestoreModel) {
        if self.item.face_restore != model {
            self.item.face_restore = model;
            self.save_logged();
        }
    }
    pub fn set_background_removal(&mut self, model: BackgroundRemovalModel) {
        if self.item.background_removal != model {
            self.item.background_removal = model;
            self.save_logged();
        }
    }
    pub fn set_subject_model(&mut self, model: SubjectModel) {
        if self.item.subject_model != model {
            self.item.subject_model = model;
            self.save_logged();
        }
    }
    pub fn set_upscale(&mut self, upscale: bool) {
        if self.item.upscale != upscale {
            self.item.upscale = upscale;
            self.save_logged();
        }
    }
    pub fn add(&mut self, prompt: String) {
        self.item.prompts.push(prompt);
        self.save_logged();
    }
    pub fn remove(&mut self, index: usize) {
        if index < self.item.prompts.len() {
            self.item.prompts.remove(index);
            self.save_logged();
        }
    }

    fn save_logged(&mut self) {
        if let Err(e) = self.save() {
            eprintln!("failed to save {}: {e}", self.path.display());
        }
    }

    fn save(&mut self) -> anyhow::Result<()> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)?;
        }
        let content = serde_json::to_string_pretty(&self.item)?;
        fs::write(&self.path, &content)?;
        Ok(())
    }

    /// Pulls settings from the old split files (settings in the output folder,
    /// model path next to the executable). The old files are left untouched.
    fn migrate_legacy() -> Option<ConfigItem> {
        let mut item = ConfigItem::default();
        let mut found = false;

        let legacy_settings = Config::output_dir().join(LEGACY_CONFIG_FILE);
        if let Ok(text) = fs::read_to_string(&legacy_settings) {
            if let Ok(old) = serde_json::from_str::<ConfigItem>(&text) {
                item = old;
                found = true;
            }
        }

        if let Some(model) = Config::legacy_model_root() {
            item.model_root = model;
            found = true;
        }

        found.then_some(item)
    }

    fn legacy_model_root() -> Option<String> {
        let path = std::env::current_exe()
            .ok()?
            .parent()?
            .join(LEGACY_MODEL_FILE);
        let text = fs::read_to_string(path).ok()?;
        let json: serde_json::Value = serde_json::from_str(&text).ok()?;
        json.get("model")?.as_str().map(str::to_owned)
    }

    /// Rendered images (face restore, remove-bg, GPT) go here; kept separate
    /// from the config file so the settings stay easy to find.
    pub fn output_dir() -> PathBuf {
        let output_dir = std::env::var("LOCALAPPDATA")
            .map(|p| PathBuf::from(p).join("QuickRestore").join("output"))
            .unwrap_or_else(|_| std::env::temp_dir().join("quickrestore"));
        let _ = fs::create_dir_all(&output_dir);
        output_dir
    }
}
