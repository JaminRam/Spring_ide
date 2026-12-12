# First-build verification • 2026-12-12

Linux x86_64, Debian 13, Rust 1.88.0. Run from the project root with Python 3 installed.

```sh
cargo fmt --check
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
cargo build --locked --release
```

All passed locally. Six unit tests cover saves, input size and binary checks, Unicode highlighting, settings conflicts, PostgreSQL arguments and embedded commands. Two [CLI tests](../tests/cli.rs) cover real Python success/failure and multi-statement SQLite persistence and errors.

## Smoke checks

| Path | Reproduction | Observed |
|---|---|---|
| Desktop | Launch a disposable copy of [readings.py](../examples/readings.py) in Xvfb at 1180×760. Edit, Ctrl+S, F5. Open report.sql and click Run. | Saved a comment to disk. The final release retest displayed all Python results and four SQL rows after increasing the initial output height. [Python](python.png) · [SQL](sqlite.png) |
| Python | spring-ide run examples/readings.py | 21.85 °C |
| SQLite | spring-ide run examples/report.sql | 4 rows sorted from 22.3 to 21.4 |
| PostgreSQL | spring-ide postgres examples/mean.sql with a libpq service pointed at a disposable local PostgreSQL 17.12 cluster over a private Unix socket | One row, 21.8500000000000000. Cluster stopped after test. |
| Arduino | spring-ide run examples/blink/src/main.cpp in a copy with PlatformIO 6.2.0 in the configured Python venv | Uno, atmelavr 5.3.0, firmware.hex built, 924 bytes flash and 9 bytes static RAM |
| MicroPython | python -m mpremote --version | 1.29.0. Command construction covered by unit tests only. |

## Limits and follow-up

The stripped release executable measured 10,770,640 bytes (10.27 MiB). The final Linux process showed 79,024 KiB RSS after running both examples under a virtual display. That is above the 50 MB idle goal in this configuration. It includes graphics overhead and is not a controlled idle benchmark. Record hardware-accelerated results, cold starts, latency and process-tree memory before claiming performance targets.

No board was connected. Upload, serial communication, native file dialogs on a full desktop, Windows and macOS remain unverified locally. Do not interpret this as a security audit. No agent or secrets integration is enabled.

## Responsiveness baseline

The priority is a responsive editor with low idle overhead. Treat 50 MB as a stretch goal. Under Linux Xvfb at 1180×760, five consecutive launches of the release executable with examples/readings.py took **179, 100, 92, 89 and 145 ms** from process creation to detection of the mint Run button in the X11 framebuffer. Median **100 ms**, warm filesystem caches, polling every 4 ms. This measures visible UI, not typing latency or cold startup.

After two seconds settling on the fifth launch, /proc/PID/stat showed no measurable increase in user plus system CPU ticks over 15 seconds. Resident memory was **77.0 MiB** from /proc/PID/statm. This excludes the virtual display server. Repeat on target hardware with focus, active typing and a larger project before comparing toolkits.

## Workspace navigation • 2026-12-12

Twelve tests passed locally, including 35-level reveal and collapse, non-overwriting creation, Unicode search and comment detection. Formatting and strict Clippy passed. In the Linux release UI, opened src/sensors/temperature/readings.py, ran Python, expanded firmware/uno/src alongside it and used Ctrl+Shift+P to filter commands. The TODO command found a Python TODO and C++ FIXME. Clicking the Python result selected line 10. See [tree](navigation.png), [palette](commands.png) and [tasks](tasks.png).

The previous [CI run](https://github.com/JaminRam/Spring_ide/actions/runs/49041686793) also passed automated tests, release builds and packaged CLI smoke checks on Linux x64, Windows x64, macOS arm64 and macOS x64. This does not verify native interactions on every desktop.

### Large explorer check

Linux Xvfb 1180×760. Open examples/readings.py copied into a folder with 5,000 empty file-N.py siblings. Five warm launches detected the Run button in 238, 180, 135, 113, 104 ms before visible-row layout and 114, 123, 88, 85, 95 ms afterward. Median changed from 135 to 95 ms. The fifth process showed 96.4 and 77.8 MiB RSS respectively, with no measurable CPU ticks in either eight-second idle sample. Verified automatic scroll to the final file. These short samples are environment-specific.

Also exercised folder expansion with arrow keys and created an empty subfolder using + Folder on the Linux desktop.

The path-completion pass added a thirteenth test covering nested relative links, spaces, Unicode prefixes, directory separators and workspace boundaries. Verified insertion of ./readings.py by clicking its suggestion after typing a quoted ./r in a disposable file. This is path completion only. Language-server symbol completion remains planned.
