#[allow(dead_code, unused)]
use crate::canvas::{Canvas, Fonts, TemplateLine, Typeface, draw_scale_legend, draw_text_block};
use compnode_textures::{Page, SmartObject, Texture, TexturesDatabase, timed};
use gui::Icon;
use gui::core::{Image, ImageFit};
use gui::prelude::*;
use gui::widgets::TextField;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
pub const DB_PATH: &str = r"E:\_CODE\rust\rembg\ASSETS.redb";
pub const SMARTOBJECT_PATH: &str = r"I:\_GOOGLE DRIVE\GOOGLE DRIVE RK\THUMBNAIL\_ROOT\smartobject\";
pub const TEXTURE_PATH: &str = r"D:\FREETEXTURE\";

pub use AppMessage as AM;
pub use AppMessage::SmartObjectMessage as AT;
pub use AppMessage::TextureMessage as ATM;
pub use AppMessage::UpdateSettings as MS;
pub type SM = SmartObjectMessage;
pub type TM = TextureMessage;
pub type US = UpdateSettings;

pub const SMARTOBJECT_PAGE: usize = 50;
pub const TEXTURE_PAGE: usize = 50;
pub const WIN_SIZE_CAP: &[(f32, f32); 2] = &[(300.0f32, 600.0f32), (300.0f32, 50.0f32)];
pub const BASE_WIDTH: u32 = 192 * 2;
pub const BASE_HEIGHT: u32 = 108 * 2;

#[macro_export]
macro_rules! ps {
    ($self:ident,$stat:ident,$status:expr) => {
        $self.ps_status.processing_status = Status::$stat;
        $self.ps_status.status = $status;
    };
    ($stat:ident,$status:expr) => {{
        let p = ProgressStatus::new(Status::$stat, $status);
        p
    }}; //     ($proc:expr,$stat:expr) => {
        //         ProgressStatus::new($proc, $stat)
        //     };
        //     ($stat:expr,$data:ident) => {
        //         let mut status = ProgressStatus::new(Status::Error, $stat);
        //         status.raw_data = $data;
        //     };
        //
        //     ($stat:expr) => {
        //         ProgressStatus::new(Status::Error, $stat)
        //     };
}

macro_rules! define_select {
    ($name:ident, $message:ident, $items:expr,$sel:expr) => {
        #[derive(Clone, Default)]
        pub enum $message {
            #[default]
            Toggle,
            Select(usize),
        }

        #[derive(Clone)]
        pub struct $name {
            pub items: Vec<String>,
            pub selected: usize,
            pub select_open: bool,
        }

        impl Default for $name {
            fn default() -> Self {
                Self {
                    items: $items,
                    selected: $sel,
                    select_open: false,
                }
            }
        }
    };
}

define_select!(
    FaceRestore,
    FaceRestoreMessage,
    vec!["GFPAGAN v1.4".into(), "GPEN-BFR-512".into()],
    0
);
define_select!(
    BGRemoval,
    BGRemovalMessage,
    vec!["RMBG 1.4".into(), "BiRefNet".into()],
    0
);
define_select!(
    SelectSubjectModel,
    SelectSubjectModelMessage,
    vec![
        "U2-Net (320)".into(),
        "Silueta (320)".into(),
        "IS-Net (1024)".into()
    ],
    2
);
#[derive(Clone)]
pub enum ModelPathMessage {
    Update(TextField),
    Save,
}
#[derive(Clone, Default)]
pub struct ModelPath {
    pub textfield: TextField,
}
#[derive(Clone)]
pub enum PromptsMessage {
    Update(TextField),
    Add,
    Select(usize),
    Remove(usize),
}
#[derive(Clone, Default)]
pub struct Prompts {
    pub textfield: TextField,
}

#[derive(Clone)]
pub enum UpdateSettings {
    ModelPath(ModelPathMessage),
    Upscale(bool),
    FaceRestore(FaceRestoreMessage),
    BGRemoval(BGRemovalMessage),
    SelectSubjectModel(SelectSubjectModelMessage),
    Prompts(PromptsMessage),
}

#[derive(Clone)]
pub enum AppMessage {
    Close,
    FaceRestore,
    ToggleSettings,
    UpdateSettings(UpdateSettings),
    SelectSubject,
    MaskLayer,
    AddPrompt,
    SendPrompt,
    Reload,
    Abort,
    CopyLayer,
    TagInput(TextField),
    Tab(usize),
    ThumbnailTemplate(TextField),
    AppendSmartObject((String, Option<String>)),
    CreateTemplate(String),
    ThumbnailTemplateTextSize(usize),
    SmartObjectMessage(SmartObjectMessage),
    TextureMessage(TextureMessage),
    Web(WebEvent),
    EscapeKey,
    ProxyEvent(ProgressStatus),
    Expand(bool),
    ToggleWindowSize,
    RawFilter(RawFilterItem, f32),
    ColorSlider(RangeValue),
    Colors([Color; 3]),
    ColorDialog(bool),
    OpenAccordion(usize),
}
#[derive(Clone)]
pub enum TextureMessage {
    TextureQuery(String),
    TextureEnter(usize),
    TextureActive(usize),
    TexturePage(i32),
}
#[derive(Clone)]
pub enum SmartObjectMessage {
    SmartObjectQuery(TextField),
    SmartObjectEnter(usize),
    SmartObjectActive(usize),
    SmartObjectPage(i32),
}

fn unique_text(data: &[String]) -> HashMap<String, String> {
    let mut used = HashSet::new();
    let mut result = HashMap::new();

    for item in data {
        let Some(first) = item.chars().next() else {
            continue;
        };

        let mut ch = first;

        while used.contains(&ch) {
            ch = char::from_u32(ch as u32 + 1).unwrap();
        }

        used.insert(ch);

        let modified = format!("{}{}", ch, &item[first.len_utf8()..]);

        result.insert(item.clone(), modified);
    }

    result
}
#[derive(Clone)]
pub struct Textures {
    db: Option<TexturesDatabase>,
    pub grid_filter: TextField,
    pub grid_active: Option<usize>,
    pub grid_page: usize,
    pub grid_pick: Option<String>,
    pub smartobject_hits: Rc<Vec<SmartObject>>,
    pub texture_hits: Rc<Vec<Texture>>,
    pub texture_categories: HashMap<String, String>,
    pub latest_category: Option<String>,
    pub total: usize,
    pub thumbs: Rc<RefCell<HashMap<String, gui::core::Image>>>,
}
impl Textures {
    pub fn new(db: Option<TexturesDatabase>) -> Self {
        let mut t = Textures {
            db,
            grid_filter: TextField::new(""),
            grid_active: None,
            grid_page: 0,
            grid_pick: None,
            smartobject_hits: Rc::new(Vec::new()),
            texture_hits: Rc::new(Vec::new()),
            texture_categories: HashMap::new(),

            latest_category: None,
            total: 0,
            thumbs: Rc::default(),
        };
        t.refresh_smartobject();
        t.fetch_texture_categories();
        t
    }
    pub fn fetch_texture_categories(&mut self) {
        let Some(db) = &self.db else { return };
        match db.texture_categories() {
            Ok(dt) => {
                let t = unique_text(&dt);
                self.texture_categories = t;
            }
            Err(e) => eprintln!("failed to fetch texture categories {e}"),
        }
    }
    pub fn refresh_textures(&mut self) {
        let Some(db) = &self.db else { return };
        let Some(category) = &self.latest_category else {
            return;
        };
        match db.query_textures(&category, self.grid_page, TEXTURE_PAGE) {
            Ok(p) => {
                self.total = p.total;
                self.texture_hits = Rc::new(p.items.into_iter().map(|(_, o)| o).collect());
                self.grid_active = if self.texture_hits.is_empty() {
                    None
                } else {
                    Some(0)
                };
            }
            Err(e) => eprintln!("query: {e}"),
        }
    }
    pub fn refresh_smartobject(&mut self) {
        let Some(db) = &self.db else { return };
        match db.query_smartobjects(&self.grid_filter.text(), self.grid_page, SMARTOBJECT_PAGE) {
            Ok(p) => {
                self.total = p.total;
                self.smartobject_hits = Rc::new(p.items.into_iter().map(|(_, o)| o).collect());
                self.grid_active = if self.smartobject_hits.is_empty() {
                    None
                } else {
                    Some(0)
                };
            }
            Err(e) => eprintln!("query: {e}"),
        }
    }
    pub fn pages(&self, which: usize) -> usize {
        self.total.div_ceil(which).max(1)
    }
}
pub fn thumb_of_texture(
    cache: &RefCell<HashMap<String, gui::core::Image>>,
    o: &Texture,
) -> Option<gui::core::Image> {
    if let Some(i) = cache.borrow().get(&o.filepath) {
        return Some(i.clone());
    }
    let bytes = o.thumbnail().ok()?;
    let img = gui::core::Image::from_png(&bytes).ok()?;
    let mut c = cache.borrow_mut();
    if c.len() > 2000 {
        c.clear();
    } // simple bound
    c.insert(o.filepath.clone(), img.clone());
    Some(img)
}

pub fn thumb_of_smartobject(
    cache: &RefCell<HashMap<String, gui::core::Image>>,
    o: &SmartObject,
) -> Option<gui::core::Image> {
    if let Some(i) = cache.borrow().get(&o.filepath) {
        return Some(i.clone());
    }
    let bytes = o.thumbnail().ok()?;
    let img = gui::core::Image::from_png(&bytes).ok()?;
    let mut c = cache.borrow_mut();
    if c.len() > 2000 {
        c.clear();
    } // simple bound
    c.insert(o.filepath.clone(), img.clone());
    Some(img)
}

#[derive(Default)]
pub struct SettingsField {
    pub face_restore: FaceRestore,
    pub upscale: bool,
    pub bg_removal: BGRemoval,
    pub select_subject_model: SelectSubjectModel,
    pub prompts: Prompts,
    pub model_path: ModelPath,
}
pub struct Icons {
    pub ic_x: Icon,
    pub ic_square: Icon,
    pub ic_settings: Icon,
    pub ic_scan: Icon,
    pub ic_rotate_cw: Icon,
    pub ic_play: Icon,
    pub ic_path_op_exclude: Icon,
    pub ic_move: Icon,
    pub ic_layers: Icon,
    pub ic_palette: Icon,
    pub ic_brush_cleaning: Icon,
    pub ic_sparkles: Icon,
    pub ic_triangle_alert: Icon,
    pub ic_chevron_left: Icon,
    pub ic_sun: Icon,
    pub ic_sliders_horizontal: Icon,
}
const TEMPLATE: &[(&str, &str); 3] = &[
    ("rhc", "RHC-RHC-2025-NEW.psd"),
    ("repot", "RHC-DICECAR.psd"),
    ("kcp", "KERENCADASPODCAST2026.psdt"),
];
pub struct Thumbnail {
    fonts: Option<Fonts<'static>>, // 'static works with include_bytes!
    pub templates: Vec<(String, String)>,
    canvas: Canvas,
    pub lines: Vec<TemplateLine>,
    typeface: Typeface,
    pub dirty: bool,
}
// { text: "BREAKING", fontSize: 98, fontHeight: 72, italic: true },
// { text: "NEWS", fontSize: 80, fontHeight: 59 },
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LineData {
    text: String,
    font_size: f32,
    font_height: f32,
    word_gap: f32,
    italic: bool,
}

impl Thumbnail {
    //     pub fn modify(mut self) -> Template {
    //         let keren_cadas = self.name.contains("KERENCADAS");
    //         let gap = self.gap;
    //         for t in &mut self.content {
    //             if let Some(&fnt_size) = TEXT_SIZE.get(t.scale as usize) {
    //                 t.font_size = Some(fnt_size);
    //                 let which_font = match keren_cadas {
    //                     true => FONT_ANTON,
    //                     false => FONT_UNISANS,
    //                 };
    //                 t.font_height = Some(font_height(fnt_size as u32, which_font));
    //             }
    //         }
    //         let total_height =
    //             self.content
    //                 .iter()
    //                 .filter(|c| c.include)
    //                 .enumerate()
    //                 .fold(0, |acc, (i, line)| {
    //                     let height = line.font_height.unwrap_or_default();
    //                     let gap_amount = if i < self.content.len() - 1 { gap } else { 0 };
    //                     acc + height + gap_amount
    //                 });
    //         self.total_height = Some(total_height);
    //
    //         self
    //     }
    //     #[allow(unused)]
    //     pub fn stringify(self) -> String {
    //         serde_json::to_string_pretty(&UserEvent::Template { template: self }).unwrap()
    //     }
}
const RANGE_UNISANS: [f32; 6] = [17.85, 20.25, 22.0, 23.8, 26.0, 27.1];
impl Thumbnail {
    pub fn scale_for(&self, index: usize) -> f32 {
        RANGE_UNISANS[index]
    }

    pub fn modify(&mut self) -> Vec<LineData> {
        self.lines
            .iter()
            .filter(|l| l.include)
            .map(|l| {
                let font_size = (BASE_HEIGHT as f32 / 169.0) * self.scale_for(l.scale);
                LineData {
                    text: l.text.clone(),
                    font_size,
                    font_height: font_size * 0.9,
                    word_gap: font_size * 0.05,
                    italic: l.italic,
                }
            })
            .collect()
    }
    pub fn new(fonts: Option<Fonts<'static>>, typeface: Typeface) -> Self {
        Self {
            fonts,
            canvas: Canvas::new(BASE_WIDTH, BASE_HEIGHT, [0x12, 0x12, 0x12]),
            templates: vec![
                ("rhc".into(), "RHC-RHC-2025-NEW.psd".into()),
                ("repot".into(), "RHC-DICECAR.psd".into()),
                ("kcp".into(), "KCP-2026.psd".into()),
            ],
            lines: Vec::new(),
            typeface,
            dirty: true,
        }
    }

    pub fn set_lines(&mut self, lines: Vec<TemplateLine>) {
        self.lines = lines;
        self.dirty = true;
    }

    pub fn set_typeface(&mut self, t: Typeface) {
        if self.typeface != t {
            self.typeface = t;
            self.dirty = true;
        }
    }

    /// Redraws only if something changed. Returns true if pixels were updated.
    pub fn update(&mut self) -> bool {
        if !self.dirty {
            return false;
        }
        self.canvas.clear(); // wipes the previous text and legend

        let scales: Vec<usize> = self
            .lines
            .iter()
            .filter(|l| l.include)
            .map(|l| l.scale)
            .collect();
        if let Some(font) = &self.fonts {
            draw_scale_legend(&mut self.canvas, &font, &scales);
            draw_text_block(&mut self.canvas, &font, &self.lines, self.typeface);
        }

        self.dirty = false;
        true
    }

    pub fn rgba(&self) -> &[u8] {
        &self.canvas.px
    }
    pub fn to_rgba_vec(&self) -> Vec<u8> {
        self.canvas.px.clone()
    }
}

#[derive(Clone, Default)]
pub struct ChatGPT {
    pub ready: bool,
    pub busy: Option<String>,
    pub next_id: u32,
    pub result: Option<Image>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Status {
    Idle,
    Processing,
    Error,
    Info,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProgressStatus {
    pub processing_status: Status,
    pub status: String,
    pub has_selection: bool,
    pub raw_data: Value,
}

impl ProgressStatus {
    pub fn new(processing_status: Status, status: impl Into<String>) -> Self {
        Self {
            processing_status,
            status: status.into(),
            has_selection: false,
            raw_data: Value::Null,
        }
    }
    pub fn get_status(&self) -> String {
        self.status.to_string()
    }
    pub fn has_selection(&self) -> bool {
        self.has_selection
    }
    pub fn is_processing(&self) -> bool {
        match self.processing_status {
            Status::Processing => true,
            _ => false,
        }
    }
}
pub enum Cmd {
    SendText(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RawFilterItem {
    Temp,
    Tint,
    Texture,
    Clarity,
    Sharpen,
    SharpenRadius,
    SharpenDetail,
    NoiseReduction,
    NoiseReductionDetail,
}

impl RawFilterItem {
    pub fn to_str(&self) -> &'static str {
        match self {
            Self::Temp => "temp",
            Self::Tint => "tint",
            Self::Texture => "texture",
            Self::Clarity => "clarity",
            Self::Sharpen => "sharpen",
            Self::SharpenRadius => "sharpen_radius",
            Self::SharpenDetail => "sharpen_detail",
            Self::NoiseReduction => "noise_reduction",
            Self::NoiseReductionDetail => "noise_reduction_detail",
        }
    }
    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "temp" => Some(Self::Temp),
            "tint" => Some(Self::Tint),
            "texture" => Some(Self::Texture),
            "clarity" => Some(Self::Clarity),
            "sharpen" => Some(Self::Sharpen),
            "sharpen_radius" => Some(Self::SharpenRadius),
            "sharpen_detail" => Some(Self::SharpenDetail),
            "noise_reduction" => Some(Self::NoiseReduction),
            "noise_reduction_detail" => Some(Self::NoiseReductionDetail),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RawfilterData {
    pub clarity: i32,
    pub noise_reduction: i32,
    pub noise_reduction_detail: i32,
    pub sharpen: i32,
    pub sharpen_detail: i32,
    pub sharpen_radius: i32,
    pub temp: i32,
    pub texture: i32,
    pub tint: i32,
}


#[derive(Debug, Clone)]
pub struct RawFilterItemData {
    pub name: RawFilterItem,
    pub min: f32,
    pub max: f32,
    pub value: f32,
    pub step: f32,
    pub show: bool,
}

pub struct RawFilter {
    pub data: Vec<RawFilterItemData>,
}
impl Default for RawFilter {
    fn default() -> Self {
        Self {
            data: vec![
                RawFilterItemData {
                    name: RawFilterItem::Temp,
                    min: -100.0,
                    max: 100.0,
                    value: 0.0,
                    step: 1.0,
                    show: false,
                },
                RawFilterItemData {
                    name: RawFilterItem::Tint,
                    min: -100.0,
                    max: 100.0,
                    value: 0.0,
                    step: 1.0,
                    show: false,
                },
                RawFilterItemData {
                    name: RawFilterItem::Texture,
                    min: -100.0,
                    max: 100.0,
                    value: 0.0,
                    step: 1.0,
                    show: true,
                },
                RawFilterItemData {
                    name: RawFilterItem::Clarity,
                    min: -100.0,
                    max: 100.0,
                    value: 0.0,
                    step: 1.0,
                    show: true,
                },

                RawFilterItemData {
                    name: RawFilterItem::Sharpen,
                    min: 0.0,
                    max: 150.0,
                    value: 0.0,
                    step: 1.0,
                    show: true,
                },
                RawFilterItemData {
                    name: RawFilterItem::SharpenRadius,
                    min: 0.5,
                    max: 3.0,
                    value: 1.0,
                    step: 0.1,
                    show: true,
                },
                RawFilterItemData {
                    name: RawFilterItem::SharpenDetail,
                    min: 0.0,
                    max: 100.0,
                    value: 25.0,
                    step: 1.0,
                    show: false,
                },
                RawFilterItemData {
                    name: RawFilterItem::NoiseReduction,
                    min: 0.0,
                    max: 100.0,
                    value: 0.0,
                    step: 1.0,
                    show: true,
                },
                RawFilterItemData {
                    name: RawFilterItem::NoiseReductionDetail,
                    min: 0.0,
                    max: 100.0,
                    value: 50.0,
                    step: 1.0,
                    show: false,
                },
            ],
        }
    }
}


impl RawfilterData {
    pub fn into_items(&self) -> Vec<RawFilterItemData> {
        vec![
            RawFilterItemData {
                name: RawFilterItem::Temp,
                min: -100.0,
                max: 100.0,
                value: self.temp as f32,
                step: 1.0,
                show: true,
            },
            RawFilterItemData {
                name: RawFilterItem::Tint,
                min: -100.0,
                max: 100.0,
                value: self.tint as f32,
                step: 1.0,
                show: true,
            },
            RawFilterItemData {
                name: RawFilterItem::Texture,
                min: -100.0,
                max: 100.0,
                value: self.texture as f32,
                step: 1.0,
                show: true,
            },
            RawFilterItemData {
                name: RawFilterItem::Clarity,
                min: -100.0,
                max: 100.0,
                value: self.clarity as f32,
                step: 1.0,
                show: true,
            },

            RawFilterItemData {
                name: RawFilterItem::Sharpen,
                min: 0.0,
                max: 150.0,
                value: self.sharpen as f32,
                step: 1.0,
                show: true,
            },
            RawFilterItemData {
                name: RawFilterItem::SharpenRadius,
                min: 0.5,
                max: 3.0,
                value: self.sharpen_radius as f32,
                step: 0.1,
                show: true,
            },
            RawFilterItemData {
                name: RawFilterItem::SharpenDetail,
                min: 0.0,
                max: 100.0,
                value: self.sharpen_detail as f32,
                step: 1.0,
                show: true,
            },
            RawFilterItemData {
                name: RawFilterItem::NoiseReduction,
                min: 0.0,
                max: 100.0,
                value: self.noise_reduction as f32,
                step: 1.0,
                show: true,
            },
            RawFilterItemData {
                name: RawFilterItem::NoiseReductionDetail,
                min: 0.0,
                max: 100.0,
                value: self.noise_reduction_detail as f32,
                step: 1.0,
                show: true,
            },
        ]
    }
}