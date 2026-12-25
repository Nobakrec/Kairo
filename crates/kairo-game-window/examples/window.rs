//! The game window alone, for testing/games/check_window.py to try on
//! Windows without building the rest of Kairo.

fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_ansi(false)
        .init();
    kairo_game_window::run()
}
