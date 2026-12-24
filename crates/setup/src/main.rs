#![windows_subsystem = "windows"]

mod install;
mod panel;
mod window;

use std::path::PathBuf;
use std::process::ExitCode;
use window::Mode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |name: &str| args.iter().any(|a| a == name);
    let silent = has("--silent");
    let from = args.iter().position(|a| a == "--from").and_then(|at| args.get(at + 1)).map(PathBuf::from);
    let result = if has("--uninstall") {
        match from {
            Some(folder) if silent => install::uninstall(&folder, |_| ()),
            Some(folder) => window::show(Mode::Remove(folder)),
            None => std::env::current_exe().and_then(|exe| install::step_aside(exe.parent().unwrap_or(&exe), silent)),
        }
    } else if silent {
        let update = has("--update");
        install::install(update, |_| (), || true).map(|outcome| {
            if update && outcome == (install::Outcome::Done { closed: true }) {
                install::launch();
            }
        })
    } else {
        window::show(if has("--update") { Mode::Update } else { Mode::Install })
    };
    if result.is_ok() { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}
