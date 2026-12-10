use crate::canvas::{Fonts, TemplateLine, Typeface};
use crate::eui::bridge;
use crate::eui::{custom_widget, data::*};
use crate::model::{
    Cmd, ProgressStatus,
    Status::{self, Idle, Processing},
};
use ab_glyph::FontRef;
use compnode_textures::TexturesDatabase;
use crossbeam_channel::{Receiver, Sender};
use gui::core::ImageFit;
use gui::prelude::*;
use gui::widgets::{self as w, TextField, theme as t};

macro_rules! ic_btn {
    ($self:ident,$ic:ident,$msg:expr) => {
        $self.ic_btn($self.icon.$ic.clone()).on_click($msg)
    };
}

#[macro_export]
macro_rules! send_to_ps {
    ($self:expr,$type:expr) => {
      if let Err(e) = $self.cmd_tx.send(Cmd::SendText(json!({"type":$type,"value":true}).to_string())){
        $self.statusbar_text = format!("Error {} cause {}",$type, e);
      }
    };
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
}
impl AppPanel {
    pub fn new(
        status_rx: Receiver<ProgressStatus>,
        remapme_tx: Sender<bool>,
        cmd_tx: Sender<Cmd>,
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
        Self::poll_all(status_rx, remapme_tx);
        Self {
            show_webpanel: false,
            icon: Self::loadicons(),
            prompt_input: TextField::new(""),
            thumbnail_template: TextField::new(""),
            add_prompt: false,
            win_size: (300., 600.),
            setting_field: SettingsField::default(),
            tab: 0,
            canvas_image: None,
            thumbnail,
            expand_button: false,
            textures: Textures::new(db),
            gpt: ChatGPT::default(),
            cmd_tx,
            statusbar_text: String::new(),
            ps_status: ProgressStatus::new(Status::Idle, "Init..."),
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
        }
    }
    fn statusbar(&self) -> Element<AM> {
        let s = &self.statusbar_text;
        let color = match self.ps_status.processing_status {
            Idle => Tone::Success,
            Processing => Tone::Info,
            Status::Error => Tone::Error,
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
                .on_click_with(move || ATM(TM::TextureGo(i)))
        })
        .name("grid")
        .w_full()
        .focusable()
        .flex_1()
        .active_cell(active)
        .on_cell_active(|i| ATM(TM::TextureActive(i)))
        .on_cell_activate(|i| ATM(TM::TextureGo(i)))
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
                .on_click_with(move || AT(SM::SmartObjectGo(i)))
        })
        .name("grid")
        .w_full()
        .focusable()
        .flex_1()
        .active_cell(active)
        .on_cell_active(|i| AT(SM::SmartObjectActive(i)))
        .on_cell_activate(|i| AT(SM::SmartObjectGo(i)))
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
        let parent = div()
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
            );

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
                ],
                self.tab,
                AM::Tab,
            ))
            .child(match self.tab {
                0 => self.thumbnail_panel(cx),
                1 => self.smartobject_panel(cx),
                2 => self.texture_panel(cx),
                _ => self.settings(cx),
            })
    }
    fn settings(&self, cx: &ViewCx) -> Element<AM> {
        //Model Folder
        // Where the onnx model live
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
                .child(content.items_end())
        };
        let fr = &self.setting_field.face_restore;
        let br = &self.setting_field.bg_removal;
        let ss = &self.setting_field.select_subject_model;

        div()
            .w_full()
            .flex_col()
            .overflow_y_scroll()
            .gap(2.)
            .child(
                w::card(
                    "Model",
                    div()
                        .w_full()
                        .flex_col()
                        .gap(1.)
                        .child(
                            div()
                                .w_full()
                                .flex_col()
                                .gap(1.)
                                .child(item_caption(
                                    "ONNX Model",
                                    "Model folder for facerestore/bgremoval/selectsubject",
                                ))
                                .child(
                                    w::text_input(&self.setting_field.prompts.textfield, |tf| {
                                        MS(US::ModelPath(ModelPathMessage::Update(tf)))
                                    })
                                    .width(cx.width - 50.)
                                    .into_element(),
                                ),
                        )
                        .child(item(
                            item_caption("Upscale", "upscale with real esregan"),
                            w::toggle("", self.setting_field.upscale, |value| {
                                MS(US::Upscale(value))
                            })
                            .into_element(),
                        ))
                        .child(item(
                            item_caption("Upscale", "upscale with real esregan"),
                            div().flex_row().gap(3.0).items_center().child(
                                w::select(&fr.items)
                                    .open(fr.select_open)
                                    .selected(fr.selected)
                                    .on_toggle(MS(US::FaceRestore(FaceRestoreMessage::Toggle)))
                                    .width(35.)
                                    .on_pick(|pos| {
                                        MS(US::FaceRestore(FaceRestoreMessage::Select(pos)))
                                    })
                                    .into_element(), // END
                            ),
                        ))
                        .child(item(
                            item_caption(
                                "Background Removal",
                                "Cut the fuckin subject out it's soul",
                            ),
                            div().flex_row().gap(3.0).items_center().child(
                                w::select(&br.items)
                                    .open(br.select_open)
                                    .selected(br.selected)
                                    .width(35.)
                                    .on_toggle(MS(US::BGRemoval(BGRemovalMessage::Toggle)))
                                    .on_pick(|pos| MS(US::BGRemoval(BGRemovalMessage::Select(pos))))
                                    .into_element(),
                            ),
                        ))
                        .child(item(
                            item_caption("Select Subject", "select subject model"),
                            div().flex_row().gap(3.0).items_center().child(
                                w::select(&ss.items)
                                    .open(ss.select_open)
                                    .selected(ss.selected)
                                    .width(35.)
                                    .on_toggle(MS(US::SelectSubjectModel(
                                        SelectSubjectModelMessage::Toggle,
                                    )))
                                    .on_pick(|pos| {
                                        MS(US::SelectSubjectModel(
                                            SelectSubjectModelMessage::Select(pos),
                                        ))
                                    })
                                    .into_element(),
                            ),
                        )),
                )
                .into_element(),
            )
            .child(
                w::card(
                    "Prompts",
                    div().child(
                        div().w_full().flex_col().child(
                            div().flex_row().gap(3.0).items_center().child(
                                w::text_area(&self.setting_field.prompts.textfield, |tf| {
                                    MS(US::Prompts(PromptsMessage::Update(tf)))
                                })
                                .width(cx.width - 50.)
                                .into_element(),
                            ),
                        ),
                    ),
                )
                .into_element(),
            )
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
            .child(div().window_drag().w_full().child(if self.add_prompt {
                div().w_full().child(
                    w::text_input(&self.prompt_input, AM::TagInput)
                        .autofocus(true)
                        .on_submit(AM::SendPrompt),
                )
            } else {
                let side = if self.expand_button {
                    div().name("setting").children([
                        ic_btn!(self, ic_rotate_cw, AM::Reload),
                        ic_btn!(self, ic_triangle_alert, AM::Abort),
                        ic_btn!(self, ic_settings, AM::ToggleSettings),
                        ic_btn!(self, ic_sun, AM::ToggleChatGPT),
                        ic_btn!(self, ic_square, AM::ToggleWindowSize),
                    ])
                } else {
                    div()
                };
                div()
                    .w_full()
                    .px(2.)
                    .child(ic_btn!(self, ic_scan, AM::FaceRestore))
                    .child(ic_btn!(self, ic_brush_cleaning, AM::SelectSubject))
                    .child(ic_btn!(self, ic_palette, AM::MaskLayer))
                    .child(ic_btn!(self, ic_layers, AM::CopyLayer))
                    .child(ic_btn!(self, ic_sparkles, AM::AddPrompt))
                    .child(div().flex_1())
                    .child(side)
                    .child(ic_btn!(
                        self,
                        ic_chevron_left,
                        AM::Expand(!self.expand_button)
                    ))
                    .pr(1.)
                    .child(ic_btn!(self, ic_x, AM::Close).hover_of("close", |c| c.bg(t::accent())))
            }))
            .child(content)
    }
}
