//! Shared command construction. Nothing in a project runs merely by opening it.
use crate::Result;
use rusqlite::{fallible_iterator::FallibleIterator, types::ValueRef, Batch, Connection};
use serde::Deserialize;
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    pub python: Option<PathBuf>,
    pub postgres_service: Option<String>,
    pub sqlite: Option<PathBuf>,
}

impl Settings {
    pub fn load(root: &Path) -> Result<Self> {
        let json = root.join("spring.json");
        let toml = root.join("spring.toml");
        match (json.try_exists()?, toml.try_exists()?) {
            (true, true) => Err("Choose one project config: spring.json or spring.toml".into()),
            (true, false) => Ok(serde_json::from_str(&fs::read_to_string(json)?)?),
            (false, true) => Ok(toml::from_str(&fs::read_to_string(toml)?)?),
            _ => Ok(Self::default()),
        }
    }

    pub fn interpreter(&self, root: &Path) -> PathBuf {
        if let Some(path) = &self.python {
            return if path.components().count() > 1 {
                root.join(path)
            } else {
                path.clone()
            };
        }
        let venv = root.join(if cfg!(windows) {
            ".venv/Scripts/python.exe"
        } else {
            ".venv/bin/python"
        });
        if venv.is_file() {
            return venv;
        }
        if let Some(conda) = env::var_os("CONDA_PREFIX") {
            let path = PathBuf::from(conda).join(if cfg!(windows) {
                "python.exe"
            } else {
                "bin/python"
            });
            if path.is_file() {
                return path;
            }
        }
        if cfg!(windows) {
            "python".into()
        } else {
            "python3".into()
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Target {
    Python,
    MicroPython,
    Sqlite,
    Postgres,
    Build,
    Upload,
}

impl Target {
    pub fn choices(path: &Path) -> &'static [Self] {
        use Target::*;
        match path
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase()
            .as_str()
        {
            "py" => &[Python, MicroPython],
            "sql" => &[Sqlite, Postgres],
            "cpp" | "cc" | "c" | "ino" | "h" | "hpp" => &[Build, Upload],
            _ => &[],
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Python => "Python",
            Self::MicroPython => "MicroPython",
            Self::Sqlite => "SQLite",
            Self::Postgres => "PostgreSQL",
            Self::Build => "Build",
            Self::Upload => "Upload",
        }
    }
    pub fn command(self, root: &Path, file: &Path, settings: &Settings) -> Result<Command> {
        if !Self::choices(file).contains(&self) {
            return Err("Unsupported file for this action".into());
        }
        let mut cmd = match self {
            Self::Python | Self::MicroPython => {
                let mut c = Command::new(settings.interpreter(root));
                if self == Self::Python {
                    c.arg("-u");
                } else {
                    c.args(["-m", "mpremote", "run"]);
                }
                c.arg(file);
                c
            }
            Self::Sqlite => {
                // Run SQLite out of process so Stop works even during a long query.
                let mut c = Command::new(env::current_exe()?);
                c.arg("sqlite").arg(file).arg(
                    root.join(
                        settings
                            .sqlite
                            .as_deref()
                            .unwrap_or(Path::new("spring.sqlite3")),
                    ),
                );
                c
            }
            Self::Postgres => {
                let service=settings.postgres_service.as_deref().filter(|s|!s.trim().is_empty())
                    .ok_or("Set postgres_service in spring.json or spring.toml to a libpq service name")?;
                let mut c = Command::new("psql");
                c.env("PGSERVICE", service)
                    .args(["-X", "-w", "-v", "ON_ERROR_STOP=1", "-P", "pager=off", "-f"])
                    .arg(file);
                c
            }
            Self::Build | Self::Upload => {
                let dir = file
                    .ancestors()
                    .skip(1)
                    .find(|d| d.starts_with(root) && d.join("platformio.ini").is_file())
                    .ok_or("Open a PlatformIO project with platformio.ini inside the workspace")?;
                let mut c = Command::new(settings.interpreter(root));
                c.args(["-m", "platformio", "run", "--project-dir"])
                    .arg(dir);
                if self == Self::Upload {
                    c.args(["-t", "upload"]);
                }
                c
            }
        };
        cmd.current_dir(root);
        Ok(cmd)
    }
}

pub fn sqlite(file: &Path, db: &Path) -> Result<()> {
    let sql = fs::read_to_string(file)?;
    let conn = Connection::open(db)?;
    // SQLite's parser handles trigger bodies and quoted semicolons correctly.
    let mut statements = Batch::new(&conn, &sql);
    while let Some(mut stmt) = statements.next()? {
        let count = stmt.column_count();
        if count == 0 {
            println!("{} row(s) changed", stmt.execute([])?);
            continue;
        }
        println!("{}", stmt.column_names().join(" | "));
        let mut rows = stmt.query([])?;
        let mut n = 0;
        while let Some(row) = rows.next()? {
            let mut values = Vec::new();
            for i in 0..count {
                values.push(match row.get_ref(i)? {
                    ValueRef::Null => "NULL".into(),
                    ValueRef::Integer(v) => v.to_string(),
                    ValueRef::Real(v) => v.to_string(),
                    ValueRef::Text(v) => String::from_utf8_lossy(v).into_owned(),
                    ValueRef::Blob(v) => format!("<{} bytes>", v.len()),
                });
            }
            println!("{}", values.join(" | "));
            n += 1;
        }
        println!("({n} rows)");
    }
    if !conn.is_autocommit() {
        return Err("Uncommitted transaction rolled back. Add COMMIT to persist changes.".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn both_config_formats_and_conflict() -> Result<()> {
        let d = tempfile::tempdir()?;
        let root = d.path();
        let json = root.join("spring.json");
        fs::write(
            &json,
            r#"{"python":"custom/python","postgres_service":"demo"}"#,
        )?;
        let config = Settings::load(root)?;
        assert_eq!(config.interpreter(root), root.join("custom/python"));
        fs::write(
            root.join("spring.toml"),
            "python='custom/python'\npostgres_service='demo'",
        )?;
        assert!(Settings::load(root).is_err());
        fs::remove_file(json)?;
        let other = Settings::load(root)?;
        assert_eq!(other.interpreter(root), config.interpreter(root));
        assert_eq!(other.postgres_service, config.postgres_service);
        Ok(())
    }
    #[test]
    fn postgres_requires_a_service_and_disables_prompts() {
        let root = Path::new(".");
        let file = Path::new("query.sql");
        let mut config = Settings::default();
        assert!(Target::Postgres.command(root, file, &config).is_err());
        config.postgres_service = Some("demo".into());
        let cmd = Target::Postgres.command(root, file, &config).unwrap();
        assert!(cmd.get_args().any(|a| a == "-w"));
        assert!(cmd
            .get_envs()
            .any(|(key, v)| key == "PGSERVICE" && v.unwrap() == "demo"));
    }
    #[test]
    fn embedded_upload_is_explicit() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        let file = root.join("src/main.cpp");
        let settings = Settings::default();
        assert!(Target::Build.command(root, &file, &settings).is_err());
        fs::write(root.join("platformio.ini"), "[env:uno]")?;
        for target in [Target::Build, Target::Upload] {
            let cmd = target.command(root, &file, &settings)?;
            assert_eq!(
                cmd.get_args().any(|a| a == "upload"),
                target == Target::Upload
            );
        }
        let micro = Target::MicroPython.command(root, &root.join("board.py"), &settings)?;
        assert!(micro.get_args().any(|a| a == "mpremote"));
        Ok(())
    }
}
