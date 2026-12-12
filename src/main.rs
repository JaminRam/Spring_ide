mod completion;
mod desktop;
mod document;
mod explorer;
mod job;
mod syntax;
mod tasks;

use std::{env, path::Path, process::ExitCode};
use tasks::{Settings, Target};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("Spring IDE: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<()> {
    let args: Vec<_> = env::args().skip(1).collect();
    let root = env::current_dir()?;
    match args.as_slice() {
        [op, file, db] if op == "sqlite" => tasks::sqlite(Path::new(file), Path::new(db)),
        [op, file] => {
            let path = Path::new(file).canonicalize()?;
            let target = match op.as_str() {
                "run" => *Target::choices(&path)
                    .first()
                    .ok_or("Unsupported file extension")?,
                "postgres" => Target::Postgres,
                "micro" => Target::MicroPython,
                "upload" => Target::Upload,
                _ => return Err("Unknown command. See --help".into()),
            };
            let mut cmd = target.command(&root, &path, &Settings::load(&root)?)?;
            let status = cmd
                .status()
                .map_err(|e| format!("Cannot start {:?}: {e}", cmd.get_program()))?;
            if status.success() {
                Ok(())
            } else {
                Err(format!("{} failed: {status}", target.label()).into())
            }
        }
        [op] if matches!(op.as_str(), "-h" | "--help") => {
            println!("spring-ide [FOLDER|FILE]\nspring-ide run FILE  (Python, SQLite, PlatformIO build)\nspring-ide postgres FILE.sql | micro FILE.py | upload FILE.cpp\nspring-ide sqlite FILE.sql DATABASE");
            Ok(())
        }
        [] => desktop::launch(root),
        [path] => desktop::launch(Path::new(path).canonicalize()?),
        _ => Err("See --help".into()),
    }
}
