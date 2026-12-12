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
