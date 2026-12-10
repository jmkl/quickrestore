#[allow(dead_code, unused)]
use crate::canvas::{Canvas, Fonts, TemplateLine, Typeface, draw_scale_legend, draw_text_block};
use crate::model::ProgressStatus;
use compnode_textures::{Page, SmartObject, Texture, TexturesDatabase, timed};
use gui::Icon;
use gui::core::{Image, ImageFit};
use gui::prelude::*;
use gui::widgets::{TextField, theme as t};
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
}
#[derive(Clone, Default)]
pub struct ModelPath {
    pub textfield: TextField,
}
#[derive(Clone)]
pub enum PromptsMessage {
    Update(TextField),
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
    ThumbnailTemplateTextSize(usize),
    SmartObjectMessage(SmartObjectMessage),
    TextureMessage(TextureMessage),
    Web(WebEvent),
    EscapeKey,
    ProxyEvent(ProgressStatus),
    Expand(bool),
    ToggleChatGPT,
    ToggleWindowSize,
}
#[derive(Clone)]
pub enum TextureMessage {
    TextureQuery(String),
    TextureGo(usize),
    TextureActive(usize),
    TexturePage(i32),
}
#[derive(Clone)]
pub enum SmartObjectMessage {
    SmartObjectQuery(TextField),
    SmartObjectGo(usize),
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
}

pub struct Thumbnail {
    fonts: Option<Fonts<'static>>, // 'static works with include_bytes!
    canvas: Canvas,
    pub lines: Vec<TemplateLine>,
    typeface: Typeface,
    pub dirty: bool,
}
impl Thumbnail {
    pub fn new(fonts: Option<Fonts<'static>>, typeface: Typeface) -> Self {
        Self {
            fonts,
            canvas: Canvas::new(BASE_WIDTH, BASE_HEIGHT, [0x12, 0x12, 0x12]),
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
