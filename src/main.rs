mod analysis;
mod app;
mod audio;
mod background;
mod capture_history;
mod color_picker;
mod colors;
mod controller;
#[cfg(feature = "development")]
mod development;
mod dropdown;
mod global_bar;
mod help;
mod icons;
mod issues;
mod layers;
mod macros;
mod media;
mod midi;
mod milkdrop;
mod modulation;
mod modules;
mod output;
mod parameter;
mod performance;
mod power;
mod project;
mod project_menu;
mod recording;
mod scenes;
mod shortcuts;
mod signals;
mod theme;
mod visualizer_catalog;
mod visuals;
mod window_chrome;
mod workspace;
mod workspace_ui;

use eframe::egui;

fn main() -> eframe::Result {
    if std::env::args()
        .skip(1)
        .any(|arg| arg == "--version" || arg == "-V")
    {
        println!(
            "Symphos {} · build {}{}",
            env!("CARGO_PKG_VERSION"),
            env!("SYMPHOS_BUILD_ID"),
            if cfg!(feature = "development") {
                " · development"
            } else {
                ""
            }
        );
        return Ok(());
    }
    let args: Vec<_> = std::env::args().collect();
    let package_dir = workspace::directory().join("visualizer-packages");
    let install = args
        .iter()
        .position(|arg| arg == "--install-visualizer")
        .map(|i| {
            let path = args.get(i + 1).ok_or("Supply a visualizer package file")?;
            visualizer_catalog::contours::install(std::path::Path::new(path), &package_dir, None)
        });
    if let Some(result) =
        install.or_else(|| visualizer_catalog::season::command(&args, &package_dir))
    {
        match result {
            Ok(message) => println!("{message}"),
            Err(error) => {
                eprintln!("{error}");
                std::process::exit(1);
            }
        }
        return Ok(());
    }
    visualizer_catalog::contours::load(&package_dir);
    visualizer_catalog::season::initialize(
        &package_dir,
        args.iter().any(|arg| arg == "--core-suite"),
    );
    if args.iter().any(|arg| arg == "--list-visualizers") {
        println!(
            "{}",
            serde_json::to_string_pretty(&visualizer_catalog::season::active_packages())
                .expect("serialize bundled catalog")
        );
        return Ok(());
    }
    #[cfg(not(feature = "development"))]
    if std::env::args().any(|arg| arg == "--dev") {
        eprintln!("Development mode requires --features development; run ./scripts/dev.sh.");
        return Ok(());
    }
    env_logger::Builder::from_env(
        env_logger::Env::default().default_filter_or("symphos=info,wgpu_core=warn"),
    )
    .init();
    issues::init();
    let mut options = eframe::NativeOptions {
        renderer: eframe::Renderer::Wgpu,
        viewport: egui::ViewportBuilder::default()
            .with_title("Symphos")
            .with_title_shown(false)
            .with_app_id("io.github.riley.Symphos")
            .with_inner_size([1440.0, 940.0])
            .with_min_inner_size(workspace::MIN_WINDOW_SIZE)
            .with_icon(app_icon()),
        ..Default::default()
    };
    if let Some(workspace) = workspace::Session::load(&workspace::directory()) {
        if let Some(size) = workspace.window_size {
            options.viewport = options.viewport.with_inner_size(size);
        }
        if let Some(position) = workspace.window_position {
            options.viewport = options.viewport.with_position(position);
        }
    }
    #[cfg(feature = "development")]
    if development::options().is_some() {
        options.viewport = options
            .viewport
            .with_title("Symphos Dev")
            .with_app_id("io.github.riley.Symphos.Dev");
    }
    eframe::run_native(
        "Symphos",
        options,
        Box::new(|context| Ok(Box::new(app::SymphosApp::new(context)))),
    )
}

fn app_icon() -> egui::IconData {
    #[cfg(feature = "development")]
    let png = include_bytes!("../assets/macos/SymphosDev.png").as_slice();
    #[cfg(not(feature = "development"))]
    let png = include_bytes!("../assets/macos/Symphos.png").as_slice();
    eframe::icon_data::from_png_bytes(png).expect("bundled Symphos icon")
}
