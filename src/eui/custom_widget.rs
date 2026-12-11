use crate::eui::data::AppMessage;
use crate::eui::data::Status::Processing;
use crate::eui::panel::AppPanel;
use gui::prelude::*;
use gui::widgets::{self as w, Slider, theme as t};
use gui::{CursorIcon, Icon};
use std::rc::Rc;
pub enum Direction {
    LtR,
    RtL,
}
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
        .child(
            div()
                .top(-0.55)
                .rounded(0.5)
                .left(1. + selected as f32 * 6.)
                .absolute()
                .layout_transition(380.0)
                .ease(Easing::spring(0.35))
                .h(5.)
                .w(5.)
                .bg(t::accent()),
        )
        .children(icons.iter().enumerate().map(|(i, l)| {
            let ic = (**l).clone();
            let f = on_select.clone();
            div()
                .id(i)
                .gap(1.)
                .items_center()
                .justify_center()
                .flex_col()
                .px(1.)
                .rounded(t::radius_field())
                .cursor(CursorIcon::Pointer)
                .child(
                    gui::ui::icon(ic)
                        .size(3.)
                        .hover(|s| s.text_color(t::danger()))
                        .transition(100.)
                        .text_color(if selected==i{t::bg()}else{t::text()})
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
    pub fn ic_btn(&self, ic: Icon, dir: Direction, delay: f32) -> Element<AppMessage> {
        let (col, stat, opacity) = match &self.ps_status.processing_status {
            Processing => (t::danger(), true, 0.5),
            _ => (t::text(), false, 1.0),
        };
        let (ent, ext) = match dir {
            Direction::LtR => (-100., -100.),
            Direction::RtL => (100., 100.),
        };
        div()
            .enter(Animation::slide_in(ent, 0., 200.0).delay(delay * 2.))
            .exit(Animation::slide_out(ext, 0., 180.0).delay(delay * 2.))
            .disabled(stat)
            .opacity(opacity)
            .p((1.0, 2.0))
            .hover(move |s| s.bg(t::color::base_300()))
            .child(
                gui::ui::icon(ic)
                    .size(3.)
                    .hover(move |s| s.text_color(t::danger()))
                    .text_color(col),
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


