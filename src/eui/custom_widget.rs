use crate::eui::data::AppMessage;
use crate::eui::panel::AppPanel;
use crate::model::Status::Processing;
use gui::prelude::*;
use gui::widgets::{self as w, theme as t};
use gui::{CursorIcon, Icon};
use std::rc::Rc;

pub fn icon_tabs<M: Clone + 'static>(
    icons: &[&Icon],
    selected: usize,
    on_select: impl Fn(usize) -> M + 'static,
) -> Element<M> {
    let on_select = Rc::new(on_select);

    div()
        .flex_row()
        .gap(1.0)
        .p(1.0)
        .rounded(t::radius_box())
        .bg(t::surface_deep())
        .children(icons.iter().enumerate().map(|(i, l)| {
            let ic = (**l).clone();
            let f = on_select.clone();
            let sel = i == selected;
            div()
                .id(i)
                .gap(1.)
                .items_center()
                .justify_center()
                .flex_col()
                .px(1.)
                .rounded(t::radius_field())
                .bg(if sel {
                    t::surface_hi()
                } else {
                    Color::TRANSPARENT
                })
                .cursor(CursorIcon::Pointer)
                .hover(|s| s.bg(t::surface()))
                .focus(|s| s.border(2.0))
                .transition(120.0)
                .child(
                    gui::ui::icon(ic)
                        .size(3.)
                        .hover(move |s| s.text_color(t::danger()))
                        .transition(100.)
                        .text_color(t::text())
                        .animate(Animation::fade_in(300.)),
                )
                .child(
                    div()
                        .transition(100.)
                        .w_full()
                        .animate(Animation::fade_in(300.))
                        .h_px(2.)
                        .bg(if sel { t::accent() } else { t::border() }),
                )
                .on_click_with(move || f(i))
        }))
}

pub fn btn<M: Clone + 'static>(label: impl Into<String>, msg: M) -> Element<M> {
    let (base, press) = (Color::TRANSPARENT, t::danger_lo());
    div()
        .h(6.0)
        .w(8.)
        .items_center()
        .justify_center()
        .rounded(0.3)
        .bg(base)
        .hover(move |s| s.bg(t::success()))
        .active(move |s| s.bg(press))
        .transition(120.0)
        .child(
            text(label)
                .nowrap()
                .text_size(10.)
                .when_disabled(|s| s.text_color(t::disabled_text())),
        )
        .on_click(msg)
}

impl AppPanel {
    pub fn ic_btn(&self, ic: Icon) -> Element<AppMessage> {
        let (col, stat, opacity) = match &self.ps_status.processing_status {
            Processing => (t::danger(), true, 0.5),
            _ => (t::text(), false, 1.0),
        };
        div()
            .disabled(stat)
            .opacity(opacity)
            .p((1.0, 2.0))
            .hover(move |s| s.bg(t::color::base_300()))
            .child(
                gui::ui::icon(ic)
                    .size(3.)
                    .hover(move |s| s.text_color(t::danger()))
                    .transition(100.)
                    .text_color(col)
                    .animate(Animation::fade_in(300.)),
            )
            .cursor(gui::CursorIcon::Pointer)
    }
    pub fn tag_btn<M>(&self, label: (&str, &str), msg: M) -> Element<M>
    where
        M: Clone + 'static,
    {
        div()
            .rounded(2.)
            .flex_col()
            .h_px(11.)
            .cursor(CursorIcon::Pointer)
            .hover(|f| f.bg(t::accent()))
            .child(
                div()
                    .flex_row()
                    .items_start()
                    .child(
                        w::label(label.1.chars().next().unwrap().to_string().to_uppercase())
                            .text_size(10.0)
                            .font_bold()
                            .text_color(t::accent())
                            .into_element(),
                    )
                    .child(w::label(label.0.to_uppercase()).text_size(10.)),
            )
            .on_click(msg)
            .child(div().w_full().h(1.).hover(|f| f.bg(t::accent())))
    }
}
