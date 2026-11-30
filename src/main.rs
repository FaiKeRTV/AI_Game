use ai_game::app::AiGameApp;
use ai_game::persistence::AppPaths;

fn main() -> eframe::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()),
        )
        .init();

    if let Err(error) = AppPaths::discover().ensure() {
        tracing::warn!(%error, "не удалось создать каталоги конфигов и сейвов");
    }

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([960.0, 600.0])
            .with_title("AI_Game"),
        ..Default::default()
    };

    eframe::run_native(
        "AI_Game",
        options,
        Box::new(|cc| Ok(Box::new(AiGameApp::new(cc)))),
    )
}
