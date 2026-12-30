#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use dioxus::desktop::{Config, LogicalSize, WindowBuilder};
use reynahub_desktop::ui::App;

fn main() {
    let config = Config::new()
        .with_window(
            WindowBuilder::new()
                .with_title("ReynaHub")
                .with_inner_size(LogicalSize::new(1280.0, 820.0))
                .with_min_inner_size(LogicalSize::new(420.0, 560.0)),
        )
        .with_background_color((255, 255, 255, 255));

    dioxus::LaunchBuilder::desktop()
        .with_cfg(config)
        .launch(App);
}
