#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[path = "../ui.rs"]
mod ui;

fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.as_slice() == ["--update"] {
        if let Err(error) = deskzoo::core::updater::run_cli() {
            eprintln!("deskzoo-ui: {error}");
            std::process::exit(1);
        }
        return;
    }
    if args.as_slice() == ["--help"] || args.as_slice() == ["-h"] {
        println!("Usage: deskzoo-ui [--update]");
        return;
    }
    if !args.is_empty() {
        eprintln!("deskzoo-ui: unknown option");
        std::process::exit(1);
    }
    if let Err(error) = ui::run() {
        eprintln!("deskzoo-ui: {error}");
        std::process::exit(1);
    }
}
