use write_app::{act, assets, files, journal, motion, window};

const HELP: &str = "\
Usage: write-app [FILE]...

Opens each file in a window of its own, or an empty document without any.

  --version  Say which version this is
  --help     Say this

WRITE_LOG=debug writes more into log.txt, which is in ~/.local/state/write-app.";

fn main() {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    match args.first().and_then(|a| a.to_str()) {
        Some("--version" | "-V") => return println!("Write {}", journal::VERSION),
        Some("--help" | "-h") => return println!("{HELP}"),
        _ => {}
    }
    let files: Vec<_> = args.into_iter().map(std::path::PathBuf::from).collect();
    gpui_platform::application().with_assets(assets::Assets).run(move |cx| {
        if let Some(f) = files::state_folder(cx) {
            journal::begin(&f);
        }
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
                    log::error!("no window: {e:#}");
                    std::process::exit(1);
                }
            })
            .detach();
        }
        cx.activate(true);
    });
}
