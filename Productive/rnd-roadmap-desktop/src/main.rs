use dioxus::desktop::{Config, LogicalSize, WindowBuilder, WindowCloseBehaviour};
use rnd_roadmap_desktop::ui::App;

fn main() {
    let config = Config::new()
        .with_window(
            WindowBuilder::new()
                .with_title("RND Roadmap")
                .with_inner_size(LogicalSize::new(1200.0, 800.0)),
        )
        .with_background_color((255, 255, 255, 255))
        // Tutup jendela ditahan (disembunyikan) agar guard bisa menampilkan dialog lebih dulu.
        .with_close_behaviour(WindowCloseBehaviour::WindowHides);

    dioxus::LaunchBuilder::desktop()
        .with_cfg(config)
        .launch(App);
}
