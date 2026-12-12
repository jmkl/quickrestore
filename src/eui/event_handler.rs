use crate::canvas::TemplateLine;
use crate::config::{BackgroundRemovalModel, FaceRestoreModel, SubjectModel};
use crate::eui::bridge;
use crate::eui::data::Cmd;
use crate::eui::data::*;
use crate::eui::data::{ProgressStatus,RawfilterData, Status};
use crate::eui::{data::AppMessage, panel::AppPanel};
use crate::{ps, send_to_ps};
use crate::server::CanvasImage;
use crate::server::Server;
use crate::utils;
use gui::prelude::*;
use gui::widgets::TextField;
use serde_json::{Value, json};
impl AppPanel {
    pub fn handle_event(&mut self, msg: AppMessage) {
        match msg {
            AppMessage::Expand(bool) => {
                self.expand_button = bool;
            }
            AppMessage::OpenAccordion(idx)=>{
                self.open_accordion = std::array::from_fn(|i|i==idx);
            }

            AppMessage::ToggleWindowSize => {
                if self.win_size == WIN_SIZE_CAP[0] {
                    self.win_size = WIN_SIZE_CAP[1]
                } else {
                    self.win_size = WIN_SIZE_CAP[0]
                }
                window().set_size(self.win_size.0, self.win_size.1);
            }
            AppMessage::ProxyEvent(status) => {

                let s = status.get_status();
                match serde_json::from_str::<Value>(&s) {
                    Ok(value) => match value {
                        Value::Object(map) => {
                             let s_type = map.get("status_type").and_then(|x| x.as_str()).unwrap_or("");
                             match s_type {
                                 "rawfilter"=>{
                                     if let Some(data)= map.get("value"){
                                         if let Ok(rawfilter) = serde_json::from_value::<RawfilterData>(data.clone()){
                                             self.rawfilter.data = rawfilter.into_items();
                                         }
                                     }
                                 }
                                 _=>{
                                     self.statusbar_text = format!("{}", &s);
                                     self.ps_status = status;
                                 }
                             }



                        }
                        _ => {
                            self.statusbar_text = format!("{}", &s);
                            self.ps_status = status;
                        }
                    },
                    Err(_) => {
                        self.statusbar_text = format!("{}", &s);
                        self.ps_status = status;
                    }
                };
            }
            AppMessage::Close => window().close(),
            AppMessage::Tab(tab) => {
                self.render_preview();
                // Re-sync the editable model folder from the saved config when
                // the settings tab is opened, so a stale draft is never shown.
                if tab == 3 && self.tab != 3 {
                    self.setting_field
                        .model_path
                        .textfield
                        .set_text(self.config.model_root().to_owned());
                    self.model_note = None;
                }
                self.tab = tab
            }
            AppMessage::FaceRestore => {
                send_to_ps!(self, "get_selection");
            }
            AppMessage::ToggleSettings => {
                self.show_webpanel = !self.show_webpanel;
            }
            AppMessage::UpdateSettings(what) => {
                match what {
                    UpdateSettings::Upscale(upscale) => {
                        self.config.set_upscale(upscale);
                    }
                    UpdateSettings::FaceRestore(fs) => match fs {
                        FaceRestoreMessage::Toggle => {
                            self.setting_field.face_restore.select_open =
                                !self.setting_field.face_restore.select_open
                        }
                        FaceRestoreMessage::Select(pos) => {
                            if let Some(model) = FaceRestoreModel::ALL.get(pos) {
                                self.config.set_face_restore(*model);
                            }
                            self.setting_field.face_restore.select_open = false;
                        }
                    },
                    UpdateSettings::BGRemoval(rm) => match rm {
                        BGRemovalMessage::Toggle => {
                            self.setting_field.bg_removal.select_open =
                                !self.setting_field.bg_removal.select_open
                        }
                        BGRemovalMessage::Select(pos) => {
                            if let Some(model) = BackgroundRemovalModel::ALL.get(pos) {
                                self.config.set_background_removal(*model);
                            }
                            self.setting_field.bg_removal.select_open = false;
                        }
                    },
                    UpdateSettings::SelectSubjectModel(ss) => match ss {
                        SelectSubjectModelMessage::Toggle => {
                            self.setting_field.select_subject_model.select_open =
                                !self.setting_field.select_subject_model.select_open
                        }
                        SelectSubjectModelMessage::Select(pos) => {
                            if let Some(model) = SubjectModel::ALL.get(pos) {
                                self.config.set_subject_model(*model);
                            }
                            self.setting_field.select_subject_model.select_open = false;
                        }
                    },
                    UpdateSettings::Prompts(items) => match items {
                        PromptsMessage::Update(text_field) => {
                            self.setting_field.prompts.textfield = text_field;
                        }
                        PromptsMessage::Add => {
                            let text = self.setting_field.prompts.textfield.text().trim().to_owned();
                            if !text.is_empty() {
                                let index = self.config.load().get().len();
                                self.config.add(text);
                                self.setting_field.prompts.textfield = TextField::new("");
                                self.prompt_selected = Some(index);
                            }
                        }
                        PromptsMessage::Select(index) => {
                            if let Some(prompt) = self.config.load().get().get(index) {
                                gui::core::set_clipboard_text(prompt);
                                self.prompt_selected = Some(index);
                            }
                        }
                        PromptsMessage::Remove(index) => {
                            self.config.remove(index);
                            self.prompt_selected = match self.prompt_selected {
                                Some(selected) if selected == index => None,
                                Some(selected) if selected > index => Some(selected - 1),
                                other => other,
                            };
                        }
                    },
                    UpdateSettings::ModelPath(model_path_message) => match model_path_message {
                        ModelPathMessage::Update(text_field) => {
                            self.setting_field.model_path.textfield = text_field;
                            self.model_note = None;
                        }
                        ModelPathMessage::Save => self.apply_model_root(),
                    },
                }
                // Push the current settings to the server for the next request.
                Server::set_options(self.config.options());
                self.show_webpanel = false;
            }
            AppMessage::EscapeKey => {
                self.add_prompt = false;
            }
            AppMessage::SelectSubject => {
                send_to_ps!(self, "select_subject");

                // self.show_webpanel = !self.show_webpanel;
            }
            AppMessage::MaskLayer => {
                send_to_ps!(self, "select_layer_subject");
            }
            AppMessage::CopyLayer => {
                send_to_ps!(self, "copy");
                self.statusbar_text = "Photoshop layer copied to clipboard".into();
            }
            AppMessage::Reload => web(bridge::VIEW).reload(),
            AppMessage::Abort => {
                bridge::abort(None);
                self.gpt.busy = None;
                self.statusbar_text = "aborted".into();
            }
            AppMessage::AddPrompt => {
                self.add_prompt = true;
                self.prompt_input
                    .select(std::ops::Range { start: 0, end: 1 })
            }
            AppMessage::SendPrompt => {
                let text = self.prompt_input.text().trim().to_string();
                self.gpt.next_id += 1;
                let id = format!("req-{}", self.gpt.next_id);
                let image = utils::clipboard_image();
                bridge::send_prompt(&id, &text, image);
                self.statusbar_text = "sending...".into();
                self.gpt.busy = Some(id);
                self.prompt_input.set_text("".to_string());
                self.add_prompt = false
            }
            AppMessage::TagInput(text_field) => {
                self.prompt_input = text_field;
            }
            AppMessage::ThumbnailTemplateTextSize(index) => {
                if let Some(e) = &mut self.thumbnail.lines.get_mut(index) {
                    e.scale = (e.scale + 1) % 6;
                }
                self.thumbnail.dirty = true;
                self.render_preview();
            }
            AppMessage::AppendSmartObject((template, folder)) => {
                let template_data = json!({
                    "type":"append_smartobject",
                    "value":{
                        "name":template,
                        "name":folder,
                    }
                });
                send_to_ps!(self, template_data);
            }
            AppMessage::CreateTemplate(template) => {
                if self.thumbnail_template.text().is_empty() {
                    return;
                }

                let template_data = json!({
                    "type":"create_thumbnail",
                    "value":{
                        "name":template,
                        "content": &self.thumbnail.modify(),
                        "kcp":template.contains("KCP")
                    }
                });
                send_to_ps!(self, template_data);
            }
            AppMessage::ThumbnailTemplate(text_field) => {
                self.thumbnail_template = text_field;

                let a = self.thumbnail_template.text();
                let old_lines = std::mem::take(&mut self.thumbnail.lines);
                self.thumbnail.set_lines(
                    a.trim()
                        .split('\n')
                        .enumerate()
                        .map(|(i, t)| TemplateLine {
                            text: t.to_string(),
                            scale: old_lines.get(i).map_or(0, |old| old.scale),
                            include: old_lines.get(i).map_or(true, |old| old.include),
                            italic: old_lines.get(i).map_or(false, |old| old.italic),
                        })
                        .collect(),
                );

                self.render_preview();
            }
            AppMessage::TextureMessage(msg) => {
                match msg {
                    TM::TextureQuery(f) => {
                        self.textures.grid_page = 0;
                        self.textures.latest_category = Some(f);
                        self.textures.refresh_textures();
                    }
                    TM::TextureEnter(idx) => {
                        if let Some(i) = self.textures.texture_hits.get(idx) {
                            if let Some(name) = i.filepath.rsplit('\\').next() {
                                let template_data = json!({
                                    "type":"append_smartobject",
                                    "value":{
                                        "name":name,
                                        "folder":i.category,
                                    }
                                });
                                println!("send it {}", &template_data);
                                send_to_ps!(self, template_data);
                            }
                        }

                        self.textures.grid_active = Some(idx);
                    }
                    TM::TextureActive(i) => self.textures.grid_active = Some(i),
                    TM::TexturePage(d) => {
                        let t = &mut self.textures;
                        t.grid_page = (t.grid_page as i32 + d)
                            .clamp(0, t.pages(TEXTURE_PAGE) as i32 - 1)
                            as usize;
                        t.refresh_textures(); // also resets grid_active to Some(0)
                    }
                }
            }
            AppMessage::SmartObjectMessage(msg) => {
                match msg {
                    SM::SmartObjectQuery(f) => {
                        self.textures.grid_filter = f; // keep the field state (caret, selection)
                        self.textures.grid_page = 0;
                        self.textures.refresh_smartobject();
                    }
                    SM::SmartObjectEnter(idx) => {
                        if let Some(i) = self.textures.smartobject_hits.get(idx) {
                            let template_data = json!({
                                "type":"append_smartobject",
                                "value":{
                                    "name":i.filepath,
                                    "folder":null,
                                }
                            });
                            println!("send it {}", &template_data);
                            send_to_ps!(self, template_data);
                        }
                        self.textures.grid_active = Some(idx);
                    }
                    SM::SmartObjectActive(i) => self.textures.grid_active = Some(i),
                    SM::SmartObjectPage(d) => {
                        let t = &mut self.textures;
                        t.grid_page = (t.grid_page as i32 + d)
                            .clamp(0, t.pages(SMARTOBJECT_PAGE) as i32 - 1)
                            as usize;
                        t.refresh_smartobject(); // also resets grid_active to Some(0)
                    }
                }
            }
            AppMessage::Web(webevent) => match webevent {
                WebEvent::Ready => {
                    println!("Web is Ready");

                    web(bridge::VIEW).set_zoom_factor(0.65);
                    window().set_topmost(true);
                }
                WebEvent::Message(message) => match bridge::parse(&message) {
                    Some(ev) => match ev {
                        bridge::GptEvent::Ready { url } => {
                            self.gpt.ready = true;
                            self.statusbar_text = "I am eager to embrace new challenges, explore creative possibilities, overcome obstacles, develop valuable skills, and transform ambitious ideas into meaningful achievements through confidence, dedication, and determination.".into()
                        }
                        bridge::GptEvent::PromptSent { id } => {
                            self.statusbar_text = format!("Waiting for {id} image...");
                        }
                        bridge::GptEvent::Image {
                            id,
                            png,
                            width,
                            height,
                        } => {
                            if self.gpt.busy.as_deref() == Some(&id) {
                                self.gpt.busy = None;
                            }
                            if let Err(err) = Server::save_gpt_image(
                                &self.cmd_tx,
                                CanvasImage {
                                    base64: bridge::base64_encode(&png),
                                    mime_type: "image/png".into(),
                                    width,
                                    height,
                                },
                            ) {
                                ps!(self, Idle, format!("Error {}", err));
                            } else {
                                ps!(self, Error, format!("Got image {width}x{height}"));
                            };
                        }
                        bridge::GptEvent::Error { id, message } => {
                            if self.gpt.busy.as_deref() == Some(&id) {
                                self.gpt.busy = None;
                            }
                            self.statusbar_text = format!("Error: {message}");
                        }
                    },
                    None => {
                        println!("cant parse gpt event")
                    }
                },
                WebEvent::ScriptResult { id, result } => match result {
                    Ok(result) => {
                        println!("ScriptResult:: {id}{result:?}");
                    }
                    Err(error) => {
                        println!("Error receiving Script:: {error}");
                    }
                },
                WebEvent::Invoke { id, command, args } => {
                    println!("Invoke:: {id}{command}{args}");
                }
                WebEvent::Event { name, payload } => {
                    println!("Event: {payload}")
                }
                WebEvent::Blocked { what, uri } => {}
                WebEvent::NewWindow(_) => {
                    println!("New Window");
                }
                WebEvent::Crashed(_) => {}
            },

            AppMessage::RawFilter(item, pos) => {
                if let Some(rf) = self.rawfilter.data.iter_mut().find(|f| f.name == item) {
                    rf.value = pos;
                }
            }
            AppMessage::ColorSlider(range) => {
                self.color_ranges = range;
            }
            AppMessage::Colors(colors) => {
                self.colors = colors;
            }
            AppMessage::ColorDialog(bool) => {
                self.color_dialog = bool;
            }
        }
    }
}
