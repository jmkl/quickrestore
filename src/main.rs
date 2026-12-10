mod anim_helper;
mod canvas;
mod config;
mod consts;
mod eui;
mod gpt;
mod gui_eframe;
mod model;
mod platform;
mod remapme_helper;
mod server;
mod tray;
mod utils;
mod widget;

use crate::config::Config;
use crate::model::{Cmd, ProgressStatus, Status};
use crate::server::Server;
use crossbeam_channel::{Sender, unbounded};
use eui::panel::AppPanel;
use gui::prelude::*;
use gui::widgets::theme as t;

fn spawn_server(model_root: String, status_tx: Sender<ProgressStatus>) -> Sender<Cmd> {
    let (tx, rx) = unbounded::<Cmd>();
    let cmd_tx = tx.clone();
    std::thread::spawn(move || {
        server::Server::run(
            tx.clone(),
            rx,
            model_root,
            status_tx,
            server::UiContext::None,
        );
    });
    cmd_tx
}

fn main() -> anyhow::Result<()> {
    // pipeline settings live in `%APPDATA%\QuickRestore\config.json`.
    let config = Config::new();
    let model_root = config.model_root().to_owned();

    let (status_tx, status_rx) = unbounded::<ProgressStatus>();
    let (remapme_tx, remapme_rx) = unbounded::<bool>();
    let _ = status_tx.send(ps!(format!("Using model root: {model_root}")));
    Server::set_options(config.options());
    let cmd_tx = spawn_server(model_root, status_tx);
    let cmd_remap = cmd_tx.clone();
    crate::remapme_helper::spawn(cmd_remap, remapme_rx);

    _ = theme_init();
    _ = run_with(
        "quick",
        (300, 600),
        WindowOptions {
            frameless: true,
            transparent: true,
            no_shadow: true,
            ..Default::default()
        },
        AppPanel::new(status_rx, remapme_tx, cmd_tx),
    )?;
    Ok(())
}

fn theme_init() {
    t::define(t::ThemeDef {
        name: "ayu-mirage".into(),
        colors: t::Tokens {
            base_100: rgb(0x1f2430),
            base_200: rgb(0x191e2a),
            base_300: rgb(0x171b24),
            base_content: rgb(0xcccac2),
            primary: rgb(0xffcc66),
            primary_content: rgb(0x171b24),
            secondary: rgb(0x73d0ff),
            secondary_content: rgb(0x171b24),
            accent: rgb(0xdfbfff),
            accent_content: rgb(0x171b24),
            neutral: rgb(0x242936),
            neutral_content: rgb(0xcccac2),
            info: rgb(0x5ccfe6),
            info_content: rgb(0x171b24),
            success: rgb(0xbae67e),
            success_content: rgb(0x171b24),
            warning: rgb(0xffd173),
            warning_content: rgb(0x171b24),
            error: rgb(0xf28779),
            error_content: rgb(0x171b24),
        },
        metrics: t::Metrics {
            ..t::Metrics::default()
        },
        ..t::ThemeDef::dark()
    });
    t::apply("ayu-mirage");
    gui::font::set_default_family("SF Pro Rounded");
}
