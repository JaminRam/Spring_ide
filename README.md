# Spring IDE

A compact native Rust editor and command-line runner for Python, PostgreSQL, SQLite and microcontrollers. The first build uses egui and OpenGL. External tools start when you run a task. There is no bundled browser, cloud account or telemetry.

![Spring IDE running the sample Python project](docs/navigation.png)

## Start here

If you already have the Linux x86_64 archive, extract it in a writable location and run `./spring-ide examples/readings.py` from inside the extracted folder. The binary was built on Debian 13. For other environments build from source below.

Install [Rust](https://rustup.rs/) 1.88 or newer with the platform C compiler and linker. SQLite is compiled in. Linux desktops need OpenGL, X11 or Wayland, and a desktop portal or Zenity for file dialogs. On Windows use the MSVC toolchain with Visual Studio C++ Build Tools. On macOS install the Xcode command line tools.

```sh
git clone --branch feature/workspace-navigation https://github.com/JaminRam/Spring_ide.git
cd Spring_ide
cargo run --locked --release -- examples/readings.py
```

Press **F5** with Python 3 installed. The average should be **21.85 °C**. Select **report.sql** in the explorer and press **Run** for four sorted rows in a local SQLite database. [View SQL screenshot](docs/sqlite.png).

For subsequent launches, run the executable in `target/release` or install with `cargo install --locked --path .`. The commands below assume it is on PATH. Launch `spring-ide .` in a project or pass a file to open its parent as the workspace. With no arguments it opens the current folder.

## Desktop controls

| Action | Shortcut or control |
|---|---|
| Pick workspace, refresh tree | Folder…, Refresh |
| Create named file, open, save, close tab | Ctrl+N, Ctrl+O, Ctrl+S, Ctrl+W |
| Find literal text | Ctrl+F, then Enter or Next |
| Undo, redo | Ctrl+Z, Ctrl+Shift+Z |
| Toggle explorer or output | Ctrl+B, Ctrl+J |
| Save and run the active file | F5 or Run. Choose the target beside Run first. |
| Stop running command | Stop |
| Override Python for the session | Python · Auto in the status bar, then choose an executable |

Use Command on macOS in place of Ctrl. Drag the explorer or output divider to resize. Tabs with a dot have unsaved changes. The editor accepts UTF-8 text up to 2 MiB, uses lightweight syntax coloring below 128 KiB and checks for external changes before writing. Copy your edits elsewhere before closing a conflicted tab. New creates a file immediately and refuses to overwrite an existing one. Refresh the explorer after external file changes. Build, cache and virtual environment folders are hidden.

### Navigate a workspace

Open the project **folder** to see sibling directories. Click a folder to expand or collapse it. After selecting a folder, use the arrow keys to navigate and Enter to open. Click a breadcrumb or **Reveal** to locate the active file. **Collapse** closes subfolders. Use the **•••** menu to include normally hidden build and environment folders. Symbolic links are skipped. Right-click for path copying or to create a file or folder inside a directory.

| Command | Action |
|---|---|
| Ctrl+Space | [Suggest relative paths](docs/path-completion.png) inside a quoted path or Markdown link. Typing ./ also triggers suggestions. Click to insert. |
| Ctrl+P | Find a file by any part of its relative path |
| Ctrl+Shift+F | Search saved workspace text and open a match at its line |
| Ctrl+Shift+P | [Filter commands](docs/commands.png), type a line number, save all, toggle panels or show Git status, unstaged diff or recent log |
| Ctrl+F | Find the next literal match or replace all matches in the current tab |
| TODO | [Collect TODO and FIXME comments](docs/tasks.png) and jump to a line. Choose Tree to return. |

Search uses the first 200 matches, skips binary content and reads text files up to 2 MiB. Save edits before searching. The TODO scan uses line-based comment detection and may miss multiline comments. Refresh to rescan external changes. Git commands require Git on PATH.

## Runners

Only run **trusted projects**. Programs, project configuration, PlatformIO hooks and psql scripts run with your account permissions. The desktop saves the current file first. Save other edited tabs before building a multi-file project. The output panel has bounded scrollback and no interactive stdin. Use the CLI for interactive programs. Stopping a command does not undo writes or guarantee termination of detached children.

```sh
spring-ide run examples/readings.py
spring-ide run examples/report.sql
spring-ide sqlite examples/mean.sql scratch.sqlite3
spring-ide postgres examples/mean.sql
spring-ide run examples/blink/src/main.cpp
spring-ide micro examples/board.py
```

**Python.** Choose a session interpreter, set a project interpreter, or let Spring look for a project .venv, active Conda environment, then python3 (python on Windows). Use that same interpreter with `-m pip` to install dependencies. For Conda, launch Spring from an activated environment or select its Python executable.

**SQLite.** SQL defaults to SQLite. By default the workspace gets a spring.sqlite3 file. Statements execute in order. Use explicit BEGIN and COMMIT for atomic changes. Otherwise earlier changes can persist after an error.

**PostgreSQL.** Install psql and configure a [libpq service](https://www.postgresql.org/docs/current/libpq-pgservice.html) outside the repository. For example, on Linux or macOS put the following in ~/.pg_service.conf and use peer authentication or a [password file](https://www.postgresql.org/docs/current/libpq-pgpass.html). Use a restricted development account.

```ini
[development]
host=localhost
dbname=engineering
user=developer
```

Set postgres_service in project settings, open mean.sql, choose PostgreSQL and click Run. The runner uses psql with no startup script or password prompt and stops on the first error. Only execute scripts you have reviewed. PostgreSQL scripts can include psql shell commands. The IDE has no built-in secret broker, production guard or agent sandbox yet.

**Microcontrollers.** Install PlatformIO and/or mpremote into the selected Python environment with `python -m pip install platformio mpremote`. Open a folder containing platformio.ini or a parent of that project. Select a C, C++, header or .ino file. Build compiles the nearest enclosing PlatformIO project. The first build may download toolchains. The example targets an Arduino Uno. Verify the board and port before explicitly selecting Upload or using `spring-ide upload examples/blink/src/main.cpp`, which writes firmware. For MicroPython, connect a compatible board and select MicroPython on a Python file. The sample prints board information. Desktop device actions ask for confirmation. CLI commands execute immediately.

## Configuration

No config is required for Python, SQLite or the bundled PlatformIO example. Place **one** optional file in the workspace root (CLI working directory). Omit unused fields. Relative paths resolve from this root. Keep credentials out of both formats.

**spring.json** (preferred)

```json
{
  "postgres_service": "development",
  "sqlite": "spring.sqlite3",
  "python": ".venv/bin/python"
}
```

**spring.toml**

```toml
postgres_service = "development"
sqlite = "spring.sqlite3"
python = ".venv/bin/python"
```

On Windows use `.venv/Scripts/python.exe` or omit python for automatic discovery. Both config files together or unknown settings produce an error when running a task.

## Development

See [verification and limitations](docs/verification.md) for test commands and measurements. [ROADMAP.md](ROADMAP.md) tracks the first build separately from future features including language servers, debugging, integrated terminal, SQL grids, serial tools and CLI-managed secrets. Update it with every milestone. Use a feature branch for substantial changes.

[MIT license](LICENSE)

### GitHub Actions downloads

On branches containing [desktop.yml](.github/workflows/desktop.yml), pushing a commit starts **Desktop builds**. Open [Actions](https://github.com/JaminRam/Spring_ide/actions), choose your branch's run and scroll to **Artifacts**. Sign in to GitHub to download a successful job's ZIP within seven days. Manual dispatch appears once the workflow is on the default branch.

- **windows-x64** — extract the ZIP, then launch spring-ide.exe.
- **linux-x64** — extract the ZIP and inner tar.gz into a new folder, then run ./spring-ide .
- **macos-arm64** (Apple Silicon) or **macos-x64** (Intel) — extract both layers and open Spring IDE.app.

These are test packages. Windows builds are unsigned and macOS builds use a local ad-hoc signature without Apple notarization. OS security controls may block them. The jobs run automated tests and command-line smoke checks. Interactive desktop testing remains separate.
