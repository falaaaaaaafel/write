use write_app::{act, assets, motion, window};

fn main() {
    let files: Vec<_> = std::env::args_os().skip(1).map(std::path::PathBuf::from).collect();
    gpui_platform::application().with_assets(assets::Assets).run(move |cx| {
        assets::load_fonts(cx);
        act::bind_keys(cx);
        motion::follow_system(cx);
        let mut starts: Vec<_> = files.into_iter().map(Some).collect();
        if starts.is_empty() {
            starts.push(None);
        }
        for file in starts {
            let window = window::open_window(file, cx);
            cx.spawn(async move |_| {
                if let Err(e) = window.await {
                    eprintln!("Write could not open a window: {e:#}");
                    std::process::exit(1);
                }
            })
            .detach();
        }
        cx.activate(true);
    });
}
