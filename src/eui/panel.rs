use crate::canvas::{Fonts, TemplateLine, Typeface};
use crate::config::{BackgroundRemovalModel, Config, FaceRestoreModel, SubjectModel};
use crate::eui::bridge;
use crate::eui::cp::ColorPickerExt;
use crate::eui::data::{
    Cmd, ProgressStatus,
    Status::{self, Idle, Processing},
};
use crate::eui::{
    custom_widget::{self, Direction},
    data::*,
};
use ab_glyph::FontRef;
use compnode_textures::TexturesDatabase;
use crossbeam_channel::{Receiver, Sender};
use gui::core::ImageFit;
use gui::prelude::*;
use gui::widgets::{self as w, Float, Pips, TextField, theme as t};

macro_rules! ic_btn {
    ($self:ident,$ic:ident,$msg:expr) => {
        $self
            .ic_btn($self.icon.$ic.clone(), Direction::LtR, 0.)
            .on_click($msg)
    };
    ($self:ident,$ic:ident,$msg:expr,$dir:ident) => {
        $self
            .ic_btn($self.icon.$ic.clone(), Direction::$dir, 0.)
            .on_click($msg)
    };
    ($self:ident,$ic:ident,$msg:expr,$dir:ident,$delay:expr) => {
        $self
            .ic_btn($self.icon.$ic.clone(), Direction::$dir, $delay)
            .on_click($msg)
    };
}

#[macro_export]
macro_rules! send_to_ps {

    ($self:expr,$type:literal) => {
      if let Err(e) = $self.cmd_tx.send(Cmd::SendText(json!({"type":$type,"value":true}).to_string())){
        $self.statusbar_text = format!("Error {} cause {}",$type, e);
      }
    };
    ($self:expr,$value:expr) => {
      if let Err(e) = $self.cmd_tx.send(Cmd::SendText($value.to_string())){
        $self.statusbar_text = format!("Error {} cause {}",$value, e);
      }
    };
}

/// Trims a prompt to at most two wrapped lines, appending `...` when the
/// remaining text does not fit. Falls back to a character budget if no text
/// measurer is available.
fn truncate_two_lines(text: &str, max_width: f32) -> String {
    let size = t::body_size(&WidgetCx::root());
    let measured = gui::core::with_text_measure(|m| m.layout(text, size, Some(max_width)));
    if let Some(layout) = measured {
        if layout.lines.len() > 2 {
            let mut lines: Vec<String> = layout.lines[..2].to_vec();
            loop {
                let mut out = lines.join("\n").trim_end().to_owned();
                out.push_str("...");
                // Make sure the ellipsis itself does not spill onto a third line.
                let fits = gui::core::with_text_measure(|m| {
                    m.layout(&out, size, Some(max_width)).lines.len() <= 2
                })
                .unwrap_or(true);
                if fits {
                    return out;
                }
                let Some(last) = lines.last_mut() else {
                    return out;
                };
                if last.pop().is_none() {
                    return out;
                }
            }
        }
        return text.to_owned();
    }

    const FALLBACK_CHARS: usize = 70;
    if text.chars().count() > FALLBACK_CHARS {
        let mut out: String = text.chars().take(FALLBACK_CHARS).collect();
        out = out.trim_end().to_owned();
        out.push_str("...");
        out
    } else {
        text.to_owned()
    }
}

pub struct AppPanel {
    pub(crate) show_webpanel: bool,
    pub(crate) icon: Icons,
    pub(crate) prompt_input: TextField,
    pub(crate) add_prompt: bool,
    pub(crate) win_size: (f32, f32),
    pub(crate) setting_field: SettingsField,
    pub(crate) tab: usize,
    pub(crate) canvas_image: Option<gui::core::Image>,
    pub(crate) thumbnail: Thumbnail,
    pub(crate) thumbnail_template: TextField,
    pub(crate) textures: Textures,
    pub(crate) gpt: ChatGPT,
    pub(crate) statusbar_text: String,
    pub(crate) cmd_tx: Sender<Cmd>,
    pub(crate) expand_button: bool,
    pub(crate) ps_status: ProgressStatus,
    pub(crate) rawfilter: RawFilter,
    pub(crate) color_ranges: RangeValue,
    pub(crate) colors: [Color; 3],
    pub(crate) color_dialog: bool,
    pub(crate) config: Config,
    /// Feedback under the model-folder field: (message, is_error).
    pub(crate) model_note: Option<(String, bool)>,
    pub(crate) prompt_selected: Option<usize>,
    pub(crate) open_accordion:[bool;3]
}
impl AppPanel {
    pub fn new(
        status_rx: Receiver<ProgressStatus>,
        remapme_tx: Sender<bool>,
        cmd_tx: Sender<Cmd>,
        config: Config,
    ) -> Self {
        let fonts = Self::load_fonts().ok();
        let mut thumbnail = Thumbnail::new(fonts, Typeface::UniSans);
        thumbnail.lines = vec![
            TemplateLine {
                text: "hello world".into(),
                scale: 3,
                include: true,
                italic: false,
            },
            TemplateLine {
                text: "cruel world we live in".into(),
                scale: 3,
                include: true,
                italic: false,
            },
        ];
        let db = TexturesDatabase::new(DB_PATH, SMARTOBJECT_PATH, TEXTURE_PATH).ok();
        let mut setting_field = SettingsField::default();
        setting_field.model_path.textfield = TextField::new(config.model_root());
        Self::poll_all(status_rx, remapme_tx);
        Self {
            show_webpanel: false,
            icon: Self::loadicons(),
            prompt_input: TextField::new(""),
            thumbnail_template: TextField::new(""),
            add_prompt: false,
            win_size: (300., 600.),
            setting_field,
            tab: 0,
            canvas_image: None,
            thumbnail,
            expand_button: false,
            textures: Textures::new(db),
            gpt: ChatGPT::default(),
            cmd_tx,
            statusbar_text: String::new(),
            ps_status: ProgressStatus::new(Status::Idle, "Init..."),
            rawfilter: RawFilter::default(),
            color_ranges: RangeValue::pair(12.0, 58.0),
            colors: [rgb(0xFFdd00), rgb(0xFFFFFF), rgb(0xFF00FF)],
            color_dialog: false,
            config,
            model_note: None,
            prompt_selected: None,
            open_accordion:[false;3]
        }
    }
    fn poll_all(status_rx: Receiver<ProgressStatus>, remapme_tx: Sender<bool>) {
        let proxy = gui::proxy::<AM>();
        std::thread::spawn(move || {
            loop {
                if let Ok(latest) = status_rx.recv() {
                    if latest.get_status() == "photoshop:connected" {
                        // The plugin opens one WebSocket per connection and reports it
                        // here; the remapper waits on this channel and reloads its
                        // script library on every connect.
                        let _ = remapme_tx.send(true);
                    }

                    proxy.send(AM::ProxyEvent(latest));
                    // self.statusbar_text = latest.status;
                }
            }
        });
    }
    fn load_fonts<'a>() -> anyhow::Result<Fonts<'a>> {
        let fonts = Fonts {
            uni_sans: FontRef::try_from_slice(include_bytes!(
                "..\\assets\\font\\uni-sans.heavy-caps.otf"
            ))?,
            uni_sans_italic: FontRef::try_from_slice(include_bytes!(
                "..\\assets\\font\\uni-sans.heavy-italic-caps.otf"
            ))
            .ok(),
            anton: FontRef::try_from_slice(include_bytes!(
                "..\\assets\\font\\uni-sans.heavy-caps.otf"
            ))?,
        };
        Ok(fonts)
    }

    fn loadicons() -> Icons {
        macro_rules! ico {
            ($n:literal) => {
                gui::icon_svg(include_str!(concat!("../assets/icons/", $n, ".svg")))
            };
        }
        Icons {
            ic_x: ico!("x"),
            ic_square: ico!("square"),
            ic_scan: ico!("scan"),
            ic_rotate_cw: ico!("rotate-cw"),
            ic_play: ico!("play"),
            ic_settings: ico!("settings"),
            ic_path_op_exclude: ico!("path-op-exclude"),
            ic_move: ico!("move"),
            ic_layers: ico!("layers"),
            ic_palette: ico!("palette"),
            ic_brush_cleaning: ico!("brush-cleaning"),
            ic_sparkles: ico!("sparkles"),
            ic_triangle_alert: ico!("triangle-alert"),
            ic_chevron_left: ico!("chevron-left"),
            ic_sun: ico!("sun"),
            ic_sliders_horizontal: ico!("sliders-horizontal"),
        }
    }
    fn statusbar(&self) -> Element<AM> {
        let s = &self.statusbar_text;
        let color = match self.ps_status.processing_status {
            Idle => Tone::Success,
            Processing => Tone::Warning,
            Status::Error => Tone::Error,
            Status::Info => Tone::Info,
        };
        div().w_full().p((2., 1.)).child(
            w::badge(if s.chars().count() > 68 {
                format!("{}...", s.chars().take(68).collect::<String>())
            } else {
                s.to_string()
            })
            .tone(color),
        )
    }

    fn texture_panel(&self, _cx: &ViewCx) -> Element<AM> {
        let categories =
            div()
                .flex_row()
                .justify_center()
                .flex_wrap()
                .gap(1.)
                .children(self.textures.texture_categories.iter().enumerate().map(
                    |(_, (cat, id))| self.tag_btn((cat, id), ATM(TM::TextureQuery(cat.clone()))),
                ));

        let (hits, thumbs, active) = (
            self.textures.texture_hits.clone(),
            self.textures.thumbs.clone(),
            self.textures.grid_active,
        );
        let total = hits.len();
        let pages = self.textures.pages(TEXTURE_PAGE);
        let page = self.textures.grid_page.min(pages - 1);

        let vgrid = virtual_grid(hits.len(), 62.0, 76.0, move |i| {
            let o = &hits[i];
            let img = thumb_of_texture(&thumbs, o);
            div()
                .flex_col()
                .items_center()
                .gap(1.0)
                .p(1.0)
                .rounded(t::radius_field())
                .border(if active == Some(i) { 0.2 } else { 0.0 })
                .active(|s| s.bg(t::accent()))
                .border_color(t::accent())
                .transition(140.0)
                .bg(if active == Some(i) {
                    t::accent().with_alpha(0.28)
                } else {
                    Color::TRANSPARENT
                })
                .hover(|s| s.bg(t::accent()))
                .child(match img {
                    Some(img) => gui::ui::image(img)
                        .w_px(60.0)
                        .h_px(74.0)
                        .image_fit(ImageFit::Cover)
                        .rounded(t::radius_field()),
                    None => div().w_px(62.0).h_px(76.0).bg(t::surface_hi()),
                })
                .on_click_with(move || ATM(TM::TextureEnter(i)))
        })
        .name("grid")
        .w_full()
        .focusable()
        .flex_1()
        .active_cell(active)
        .on_cell_active(|i| ATM(TM::TextureActive(i)))
        .on_cell_activate(|i| ATM(TM::TextureEnter(i)))
        .cell_gap(1.0, 1.0)
        .cell_stretch(true);
        div()
            .flex_col()
            .gap(3.0)
            .w_full()
            .flex_1()
            .child(categories)
            .child(div().child(w::muted(format!("{total} {}/{pages}", page + 1)).into_element()))
            .child(vgrid)
    }

    fn smartobject_panel(&self, _cx: &ViewCx) -> Element<AM> {
        let text = w::text_input(&self.textures.grid_filter, |v| AT(SM::SmartObjectQuery(v)))
            .focus_name("grid-search");
        let (hits, thumbs, active) = (
            self.textures.smartobject_hits.clone(),
            self.textures.thumbs.clone(),
            self.textures.grid_active,
        );
        let total = hits.len();
        let pages = self.textures.pages(SMARTOBJECT_PAGE);
        let page = self.textures.grid_page.min(pages - 1);

        let vgrid = virtual_grid(hits.len(), 75.0, 75.0, move |i| {
            let o = &hits[i];
            let img = thumb_of_smartobject(&thumbs, o);
            div()
                .flex_col()
                .items_center()
                .gap(1.0)
                .p(1.0)
                .rounded(t::radius_field())
                .border(if active == Some(i) { 0.2 } else { 0.0 })
                .active(|s| s.bg(t::accent()))
                .border_color(t::accent())
                .transition(140.0)
                .bg(if active == Some(i) {
                    t::accent().with_alpha(0.28)
                } else {
                    Color::TRANSPARENT
                })
                .hover(|s| s.bg(t::accent()))
                .child(match img {
                    Some(img) => gui::ui::image(img)
                        .w_px(68.0)
                        .h_px(68.0)
                        .image_fit(ImageFit::Contain)
                        .rounded(t::radius_field()),
                    None => div().w_px(68.0).h_px(68.0).bg(t::surface_hi()), // unreadable thumbnail
                })
                .on_click_with(move || AT(SM::SmartObjectEnter(i)))
        })
        .name("grid")
        .w_full()
        .focusable()
        .flex_1()
        .active_cell(active)
        .on_cell_active(|i| AT(SM::SmartObjectActive(i)))
        .on_cell_activate(|i| AT(SM::SmartObjectEnter(i)))
        .cell_gap(1.0, 1.0)
        .cell_stretch(true);
        div()
            .flex_col()
            .gap(3.0)
            .w_full()
            .flex_1()
            .child(text)
            .child(div().child(w::muted(format!("{total} {}/{pages}", page + 1)).into_element()))
            .child(vgrid)
    }
    fn thumbnail_panel(&self, cx: &ViewCx) -> Element<AM> {
        let parent =
            div()
                .flex_col()
                .gap(3.0)
                .w_full()
                .h_full()
                .justify_between()
                .items_center()
                .child(
                    w::text_area(&self.thumbnail_template, |hv| AM::ThumbnailTemplate(hv))
                        .width(cx.width - 50.)
                        .into_element(),
                )
                .child(div().flex_row().justify_center().gap(1.).children(
                    self.thumbnail.templates.iter().map(|(k, v)| {
                        button(k, AM::CreateTemplate(v.to_string())).tone(Tone::Info)
                    }),
                ))
                .child(div().w_full().flex_1().bg(t::bg()));

        match &self.canvas_image {
            Some(img) => parent.w_full().child(
                gui::ui::image(img.clone())
                    // 384,216
                    .w_frac(0.8)
                    .image_fit(ImageFit::Contain)
                    .rounded(t::radius_field()),
            ),
            None => parent,
        }
    }

    fn tabs(&self, cx: &ViewCx) -> Element<AM> {
        div()
            .p(2.)
            .flex_col()
            .gap(3.0)
            .flex_1()
            .w_full()
            .child(custom_widget::icon_tabs(
                &[
                    &self.icon.ic_layers,
                    &self.icon.ic_sparkles,
                    &self.icon.ic_scan,
                    &self.icon.ic_settings,
                    &self.icon.ic_sliders_horizontal,
                ],
                self.tab,
                AM::Tab,
            ))
            .child(match self.tab {
                0 => self.thumbnail_panel(cx),
                1 => self.smartobject_panel(cx),
                2 => self.texture_panel(cx),
                3 => self.settings_panel(cx),
                _ => self.rawfilter_panel(cx),
            })
    }
    fn rawfilter_panel(&self, cx: &ViewCx) -> Element<AM> {
        let mut rawfilter_bar = div().w_full().flex_col();
        for (i, n) in self.rawfilter.data.iter().enumerate() {
            if n.show {
                let name = n.name;
                rawfilter_bar = rawfilter_bar
                    .child(
                        div()
                            .flex_row()
                            .w_full()
                            .justify_between()
                            .child(w::label(name.to_str()))
                            .child(w::label(n.value.to_string())),
                    )
                    .child(
                        w::slider(n.value.clone(), move |pos| AppMessage::RawFilter(name, pos))
                            .step(n.step)
                            .range(n.min, n.max),
                    );
            }
        }
        let color_bar = div()
            .w_full()
            .flex_col()
            .gap(2.)
            .child(
                range_slider(&self.color_ranges, |v| AppMessage::ColorSlider(v))
                    .stops(vec![0.0, 12.0, 30.0, 58.0, 100.0])
                    .step(5.)
                    .pips(Pips::StopLabels)
                    .float(Float::Always)
                    .left_color(self.colors[0])
                    .center_color(self.colors[1])
                    .right_color(self.colors[2])
                    .handle_color(rgb(0xf59e0b)),
            )
            .child(div().flex_row().w_full().justify_center().children(
                self.colors.iter().enumerate().map(|(i, c)| {
                    div()
                        .w_px(80.)
                        .h_px(20.)
                        .bg(*c)
                        .on_click(AppMessage::ColorDialog(true))
                }),
            ))
            .overlay_if(self.color_dialog, || {
                Overlay::new(
                    crate::eui::cp::color_picker(&self.colors, AppMessage::Colors, || {
                        AppMessage::ColorDialog(false)
                    })
                    .width(180.)
                    .palette([
                        rgb(0xFFFF00),
                        rgb(0xFFac00),
                        rgb(0x00FF00),
                        rgb(0xb80707),
                        rgb(0x0000FF),
                        rgb(0xFFFFFF),
                    ]),
                    Placement::Center,
                )
                .modal()
            });
        div()
            .w_full()
            .flex_col()
            .flex_1()
            .gap(2.)
            .child(w::card("Raw Filter", rawfilter_bar))
            .child(w::card("Color", color_bar))
    }
    fn settings_panel(&self, cx: &ViewCx) -> Element<AM> {
        // Model folder and pipeline settings are persisted in `config.json`.
        let item_caption = |t, c| {
            div().flex_col().child(w::label(t).into_element()).child(
                w::label(c)
                    .italic()
                    .text_size(8.)
                    .opacity(0.8)
                    .text_color(t::color::base_content())
                    .into_element(),
            )
        };
        let item = |caption: Element<_>, content: Element<_>| {
            div()
                .justify_between()
                .w_full()
                .flex_row()
                .items_center()
                .child(caption.flex_1().w_frac(0.4))
                .child(content)
        };

        let face = self.config.load().face_restore();
        let face_idx = FaceRestoreModel::ALL
            .iter()
            .position(|m| *m == face)
            .unwrap_or(0);
        let background = self.config.load().background_removal();
        let background_idx = BackgroundRemovalModel::ALL
            .iter()
            .position(|m| *m == background)
            .unwrap_or(0);
        let subject = self.config.load().subject_model();
        let subject_idx = SubjectModel::ALL
            .iter()
            .position(|m| *m == subject)
            .unwrap_or(0);
        let prompts = self.config.load().get().clone();

        let fr = &self.setting_field.face_restore;
        let br = &self.setting_field.bg_removal;
        let ss = &self.setting_field.select_subject_model;
        // Two wrapped lines fit in the prompt row next to its remove button.
        let prompt_width = (cx.width - 100.0).max(80.0);

        div()
            .w_full()
            .flex_col()
            .flex_1()
            .gap(2.)
            .overflow_y_scroll()
            .child(
                w::accordion(
                    "Model",
                    self.open_accordion[0],
                    div()
                        .w_full()
                        .flex_col()
                        .gap(1.)
                        .child(item_caption(
                            "ONNX Model",
                            "Model folder for face restore, background removal and select subject",
                        ))
                        .overflow_y_scroll()
                        .child(
                            div()
                                .w_full()
                                .flex_row()
                                .items_center()
                                .gap(2.)
                                .child(
                                    w::text_input(&self.setting_field.model_path.textfield, |tf| {
                                        MS(US::ModelPath(ModelPathMessage::Update(tf)))
                                    })
                                    .width(cx.width - 105.)
                                    .placeholder("E:\\path\\to\\models")
                                    .on_submit(MS(US::ModelPath(ModelPathMessage::Save)))
                                    .into_element(),
                                )
                                .child(
                                    button("Save", MS(US::ModelPath(ModelPathMessage::Save)))
                                        .tone(Tone::Primary),
                                ),
                        )
                        .children(self.model_note.as_ref().map(|(note, is_error)| {
                            w::muted(note.clone())
                                .text_size(8.)
                                .italic()
                                .text_color(if *is_error { t::danger() } else { t::success() })
                        })),AppMessage::OpenAccordion(0)
                )
                .into_element(),
            )
            .child(
                w::accordion(
                    "Pipeline",
                    self.open_accordion[1],
                    div()
                        .w_full()
                        .flex_col()
                        .gap(1.)
                        .overflow_y_scroll()
                        .child(item(
                            item_caption("Face restore", "Restore detected faces"),
                            w::select(FaceRestoreModel::ALL.iter().map(|m| m.label()))
                                .open(fr.select_open)
                                .selected(face_idx)
                                .on_toggle(MS(US::FaceRestore(FaceRestoreMessage::Toggle)))
                                .width(35.)
                                .on_pick(|pos| MS(US::FaceRestore(FaceRestoreMessage::Select(pos))))
                                .into_element(),
                        ))
                        .child(w::separator())
                        .child(item(
                            item_caption("Upscale", "RealESRGAN 2×"),
                            w::toggle("", self.config.load().upscale(), |value| {
                                MS(US::Upscale(value))
                            })
                            .into_element(),
                        ))
                        .child(w::separator())
                        .child(item(
                            item_caption("Background Removal", "Cut the subject out"),
                            w::select(BackgroundRemovalModel::ALL.iter().map(|m| m.label()))
                                .open(br.select_open)
                                .selected(background_idx)
                                .width(35.)
                                .on_toggle(MS(US::BGRemoval(BGRemovalMessage::Toggle)))
                                .on_pick(|pos| MS(US::BGRemoval(BGRemovalMessage::Select(pos))))
                                .into_element(),
                        ))
                        .child(w::separator())
                        .child(item(
                            item_caption("Select Subject", "ONNX salient-object model"),
                            w::select(SubjectModel::ALL.iter().map(|m| m.label()))
                                .open(ss.select_open)
                                .selected(subject_idx)
                                .width(35.)
                                .on_toggle(MS(US::SelectSubjectModel(
                                    SelectSubjectModelMessage::Toggle,
                                )))
                                .on_pick(|pos| {
                                    MS(US::SelectSubjectModel(SelectSubjectModelMessage::Select(
                                        pos,
                                    )))
                                })
                                .into_element(),
                        )),AppMessage::OpenAccordion(1)
                )
                .into_element(),
            )
            .child(
                w::accordion(
                    "Prompts",
                    self.open_accordion[2],
                    div()
                        .w_full()
                        .flex_col()
                        .gap(2.)
                        .overflow_y_scroll()
                        .child(
                            w::text_area(&self.setting_field.prompts.textfield, |tf| {
                                MS(US::Prompts(PromptsMessage::Update(tf)))
                            })
                            .width(cx.width - 50.)
                            .rows(3)
                            .placeholder("Write a prompt to reuse…")
                            .into_element(),
                        )

                        .child(

                            div().w_full().flex_row().justify_end().child(
                                button("Add prompt", MS(US::Prompts(PromptsMessage::Add)))
                                    .tone(Tone::Primary)
                                    .disabled(
                                        self.setting_field
                                            .prompts
                                            .textfield
                                            .text()
                                            .trim()
                                            .is_empty(),
                                    ),
                            ),
                        )
                        .child(if prompts.is_empty() {
                            w::muted("No saved prompts yet.").italic().into_element()
                        } else {
                            div().overflow_y_scroll().w_full().flex_col().gap(1.).max_h(120.).children(
                                prompts.iter().enumerate().map(|(i, prompt)| {
                                    let selected = self.prompt_selected == Some(i);
                                    let prompt = truncate_two_lines(prompt, prompt_width);
                                    div()
                                        .id(i)
                                        .w_full()
                                        .flex_row()
                                        .items_center()
                                        .justify_between()
                                        .gap(1.)
                                        .py(1.)
                                        .px(2.)
                                        .rounded(t::radius_field())
                                        .bg(if selected {
                                            t::accent().with_alpha(0.28)
                                        } else {
                                            t::surface_hi()
                                        })
                                        .border(if selected { 1.0 } else { 0.0 })
                                        .border_color(t::accent())
                                        .hover(|s| s.bg(t::surface_hover()))
                                        .cursor(gui::CursorIcon::Pointer)
                                        .child(w::label(prompt).flex_1())
                                        .child(
                                            icon_button(
                                                self.icon.ic_x.clone(),
                                                MS(US::Prompts(PromptsMessage::Remove(i))),
                                            )
                                            .tone(Tone::Error),
                                        )
                                        .on_click(MS(US::Prompts(PromptsMessage::Select(i))))
                                }),
                            )
                        }),
                    AppMessage::OpenAccordion(2))
                .into_element(),
            )
    }
    /// Persists the model folder typed in settings. Rejects paths that are
    /// not an existing directory so a typo cannot break the next launch.
    pub(crate) fn apply_model_root(&mut self) {
        let root = self
            .setting_field
            .model_path
            .textfield
            .text()
            .trim()
            .to_owned();
        if root.is_empty() {
            self.model_note = Some(("Enter a folder path".to_owned(), true));
            return;
        }
        if !std::path::Path::new(&root).is_dir() {
            self.model_note = Some((format!("Not a folder: {root}"), true));
            return;
        }
        self.setting_field
            .model_path
            .textfield
            .set_text(root.clone());
        let unchanged = root == self.config.model_root();
        self.config.set_model_root(root);
        self.model_note = Some((
            if unchanged {
                "Already using this folder".to_owned()
            } else {
                "Saved — restart QuickRestore to apply".to_owned()
            },
            false,
        ));
    }
    pub(crate) fn render_preview(&mut self) {
        self.thumbnail.update().then(|| {
            gui::core::Image::from_rgba(BASE_WIDTH, BASE_HEIGHT, self.thumbnail.to_rgba_vec()).map(
                |img| {
                    self.canvas_image = Some(img);
                },
            );
        });
    }
}
impl App for AppPanel {
    type Msg = AM;
    fn keys(&self) -> Keymap<Self::Msg> {
        let mut k = Keymap::new();
        k = k.bind_typing(
            "esc",
            Action::chain([Action::Blur, Action::msg(AM::EscapeKey)]),
        );

        if !self.show_webpanel {
            if self.tab == 0 {
                for x in 0..9 {
                    k = k.bind(
                        &(x + 1).to_string(),
                        Action::msg(AM::ThumbnailTemplateTextSize(x)),
                    );
                }
            } else if self.tab == 1 {
                k = k
                    .bind("/", Action::focus("grid-search"))
                    .bind_typing("esc", Action::Blur)
                    .bind_typing("enter", Action::press("grid"))
                    .bind_typing_repeat(
                        "down",
                        Action::chain([Action::Blur, Action::nav("grid", Nav::Down)]),
                    )
                    .bind_typing_repeat(
                        "up",
                        Action::chain([Action::Blur, Action::nav("grid", Nav::Up)]),
                    )
                    .bind_typing_repeat("pagedown", Action::nav("grid", Nav::PageDown))
                    .bind_typing_repeat("pageup", Action::nav("grid", Nav::PageUp))
                    .bind_typing_repeat("alt+right", Action::msg(AT(SM::SmartObjectPage(1))))
                    .bind_typing_repeat("alt+left", Action::msg(AT(SM::SmartObjectPage(-1))));

                for (spec, nav) in [
                    ("left", Nav::Left),
                    ("right", Nav::Right),
                    ("home", Nav::Home),
                    ("end", Nav::End),
                ] {
                    k = k.bind_repeat(
                        spec,
                        Action::chain([Action::Blur, Action::nav("grid", nav)]),
                    );
                }
            } else if self.tab == 2 {
                for (realkey, v) in &self.textures.texture_categories {
                    if let Some(key) = v.chars().next() {
                        k = k.bind_typing(
                            &key.to_string(),
                            Action::msg(ATM(TM::TextureQuery(realkey.clone()))),
                        );
                    }
                }
                k = k
                    .bind_typing("enter", Action::press("grid"))
                    .bind_typing_repeat("down", Action::nav("grid", Nav::Down))
                    .bind_typing_repeat("up", Action::nav("grid", Nav::Up))
                    .bind_typing_repeat("pagedown", Action::nav("grid", Nav::PageDown))
                    .bind_typing_repeat("pageup", Action::nav("grid", Nav::PageUp))
                    .bind_typing_repeat("alt+right", Action::msg(ATM(TM::TexturePage(1))))
                    .bind_typing_repeat("alt+left", Action::msg(ATM(TM::TexturePage(-1))));

                for (spec, nav) in [
                    ("left", Nav::Left),
                    ("right", Nav::Right),
                    ("home", Nav::Home),
                    ("end", Nav::End),
                ] {
                    k = k.bind_repeat(spec, Action::nav("grid", nav));
                }
            } else {
            }
            k = k
                .bind("1", Action::msg(AM::Tab(0)))
                .bind("2", Action::msg(AM::Tab(1)))
                .bind("3", Action::msg(AM::Tab(2)))
                .bind("4", Action::msg(AM::Tab(3)));
        }
        k
    }
    fn update(&mut self, msg: Self::Msg) {
        self.handle_event(msg);
    }
    fn web_event(&self, name: &str, event: gui::core::WebEvent) -> Option<Self::Msg> {
        (name == bridge::VIEW).then(|| AM::Web(event))
    }

    fn view(&self, cx: &ViewCx) -> Element<Self::Msg> {
        let content = div()
            .flex_1()
            .sized(Size::Xs)
            .w_full()
            .flex_col()
            .child(
                div()
                    .w_full()
                    .flex_1()
                    .flex_row()
                    .child(
                        if !self.show_webpanel && (self.win_size == WIN_SIZE_CAP[0]) {
                            div()
                                .id("setting-panel")
                                .w_full()
                                .h_full()
                                .flex_col()
                                .layout_transition(100.)
                                .exit_space(ExitSpace::Collapse)
                                .enter(Animation::slide_in(-self.win_size.0, 0., 100.))
                                .exit(Animation::slide_in(-self.win_size.0, 0., 100.))
                                .child(self.tabs(cx))
                        } else {
                            div()
                        },
                    )
                    .children((self.win_size == WIN_SIZE_CAP[1]).then(|| self.statusbar()))
                    .child(
                        div()
                            .w_full()
                            .flex_1()
                            .px(2.)
                            .bg(t::surface())
                            .layout_transition(300.)
                            .child(
                                w::webview("https://chatgpt.com")
                                    .web_name(bridge::VIEW)
                                    .web_options(bridge::options())
                                    .w_full()
                                    .h_full()
                                    .id("chatgpt-wv"),
                            ),
                    ),
            )
            .children((self.win_size == WIN_SIZE_CAP[0]).then(|| self.statusbar()));

        div()
            .h_full()
            .w_full()
            .flex_col()
            .rounded(2.)
            .border(1.)
            .border_color(t::border_hi())
            .bg(t::bg())
            .child(div().window_drag().w_full().child(if self.add_prompt {
                div().w_full().child(
                    w::text_input(&self.prompt_input, AM::TagInput)
                        .enter(Animation::slide_in(0., -40., 300.))
                        .enter(Animation::slide_in(0., -40., 300.))
                        .autofocus(true)
                        .on_submit(AM::SendPrompt),
                )
            } else {
                let mut side = div()
                    .name("setting")
                    .animate_layout(450.0)
                    .ease(Easing::spring(0.3))
                    .on_mouse_enter(AM::Expand(true))
                    .on_mouse_leave(AM::Expand(false));

                if self.expand_button {
                    side = side.children([
                        ic_btn!(self, ic_rotate_cw, AM::Reload, RtL, 80.),
                        ic_btn!(self, ic_triangle_alert, AM::Abort, RtL, 60.),
                        ic_btn!(self, ic_settings, AM::ToggleSettings, RtL, 40.),
                        ic_btn!(self, ic_square, AM::ToggleWindowSize, RtL),
                    ]);
                } else {
                    side = side.child(ic_btn!(
                        self,
                        ic_chevron_left,
                        AM::Expand(!self.expand_button)
                    ));
                }

                div()
                    .w_full()
                    .px(2.)
                    .layout_transition(200.0)
                    .child(if self.ps_status.has_selection() {
                        ic_btn!(self, ic_scan, AM::FaceRestore)
                    } else {
                        div()
                    })
                    .child(
                        ic_btn!(self, ic_brush_cleaning, AM::SelectSubject, LtR)
                            .id("selectsubject"),
                    )
                    .child(ic_btn!(self, ic_palette, AM::MaskLayer, LtR, 10.).id("masklayer"))
                    .child(ic_btn!(self, ic_layers, AM::CopyLayer, LtR, 20.).id("copylayer"))
                    .child(ic_btn!(self, ic_sparkles, AM::AddPrompt, LtR, 30.).id("addprompt"))
                    .child(div().flex_1())
                    .child(side)
                    .pr(1.)
                    .child(ic_btn!(self, ic_x, AM::Close).hover_of("close", |c| c.bg(t::accent())))
            }))
            .child(content)
    }
}
