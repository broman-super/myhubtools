use dioxus::desktop::{Config, LogicalSize, WindowBuilder};
use rnd_roadmap_desktop::ui::App;

fn main() {
    let config = Config::new()
        .with_window(
            WindowBuilder::new()
                .with_title("RND Roadmap")
                .with_inner_size(LogicalSize::new(1200.0, 800.0)),
        )
        .with_background_color((255, 255, 255, 255));

    dioxus::LaunchBuilder::desktop()
        .with_cfg(config)
        .launch(App);
}
