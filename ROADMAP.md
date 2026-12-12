# Spring IDE • IDE project tracker

Updated 2026-12-12 · Implementation · Spring IDE (formerly Sprig)

## Resume here

The user authorized implementation and GitHub pushes. Desktop base **feature/desktop-mvp**. Packaging work **feature/cross-platform-builds**. Continue on **feature/workspace-navigation**, which includes both. Keep direction D (hybrid) and load external tools on demand. The table below measures this first usable slice only. The longer-term scope follows.

**Cross-platform builds • 3/3 steps** — [workflow](.github/workflows/desktop.yml) written, [Linux packaging smoke check](scripts/package.py) passed, [all four hosted targets passed on the base build](https://github.com/JaminRam/Spring_ide/actions/runs/49041686793). See [download steps](README.md#github-actions-downloads).

**Workspace navigation • 4/4 steps** — tree and recursive search verified. TODO list and command palette verified on Linux. [Code](src/explorer.rs) · [Desktop check](docs/navigation.png)

**Requested editor tools • 2/7** — TODO tree and [relative path completion](docs/path-completion.png) delivered. Remaining items in sections K and L.

**First usable build • 6/6 steps complete (100%)**

| Step | State | Reference |
|---|---|---|
| 1. Bootstrap | Done | [Manifest](Cargo.toml), [lock](Cargo.lock), [instructions](AGENTS.md) |
| 2. Shared execution and configuration | Done | [CLI](src/main.rs), [targets](src/tasks.rs) |
| 3. File and editing model | Done | [Document model and tests](src/document.rs) |
| 4. Desktop integration | Done | [Desktop](src/desktop.rs), [highlighting](src/syntax.rs), [jobs](src/job.rs) |
| 5. Verification | Done | [Test record](docs/verification.md), [CLI tests](tests/cli.rs) |
| 6. Usage and handoff | Done | [Setup and shortcuts](README.md), [measurements](docs/verification.md) |

Next — verify interactive navigation on Windows and macOS, add inline diagnostics (K) and design the CLI broker (D) before authenticated API requests. No agent sandbox or secret broker exists. Never connect agents to this developer-run prototype.

## Gantt-style plan

Columns are dependency stages with no duration estimates. ■ means planned work, ◐ means in progress, ✓ means verified. Only move to ✓ with evidence in the log. Overlap shows work that can proceed together.

| ID · Workstream | 0 Design | 1 Trials | 2 Core | 3 Tools | 4 Integration | 5 Release | 6 Expansion | Needs |
|---|---|---|---|---|---|---|---|---|
| A · UX and scope | ◐ | ◐ | | | | | | |
| B · Native GUI benchmarks | | ◐ | | | | | | A |
| C · Editor, CLI and config | | | ◐ | ■ | | | | B |
| D · Secrets and isolation | ◐ | ■ | ■ | ■ | ■ | | | A |
| E · Python | | | | ◐ | ■ | | | C |
| F · PostgreSQL and SQLite | | | | ◐ | ■ | | | C, D |
| G · Embedded devices | | | | ◐ | ■ | | | C |
| H · Extensions and agents | | | | | ■ | ■ | | C, D |
| I · End-to-end tests and packaging | | | | | ◐ | ■ | | C–H |
| J · Additional providers and targets | | | | | | | ■ | I |
| K · Navigation and code quality | | | ◐ | ■ | ■ | | | C |
| L · REST client | | | | | ■ | | | C, D |

## Scope and verification

### First-build subset verified on Linux

- [x] Open, edit, save, switch tabs and run Python in the native desktop.
- [x] Run a SQLite batch and a PostgreSQL query via a local libpq service.
- [x] Compile the bundled Arduino Uno project with PlatformIO.
- [x] Measure warm launch and idle resources. See [verification](docs/verification.md).

The larger checklists below remain open until all parts of each item are verified.

### A · Workspaces

- [ ] Default to a compact editor with hideable activity bar, file tree, tabs, breadcrumbs, Run menu, command palette, bottom tool drawer and status bar. Optional agent panel on the right. Resize, collapse and navigate panels by keyboard.
- [ ] Save per-project layouts for default, focus, Python, database, embedded, data science and custom modes. Include variable inspector, data viewer and plots. Restore layout after restart without starting hidden services.
- [ ] Graphite and mint draft (#15181B editor, #5EE4B2 accent), monochrome icons, Inter and JetBrains Mono, optional ligatures, density controls, dark/light/high-contrast themes. Check keyboard focus and contrast.

### B · Performance and platform

- [ ] Rust native desktop for Linux, Windows and macOS. Compare GPUI, Iced and egui using identical editing and scrolling workloads. Consider custom rendering only if measurements justify its maintenance cost.
- [ ] Proposed budgets on agreed hardware in release builds — cold start to first editable frame <500 ms, idle RAM <50 MB, small project <100 MB, idle CPU <0.5%, typing to paint <10 ms, base install <30 MB. Record OS, hardware, workload, repeated measurements and total process tree alongside core-only figures. Initial [Linux measurements](docs/verification.md) are available. The user prioritizes speed and low idle CPU over a hard RAM cap.
- [ ] Event-driven rendering, incremental parsing, optional installations and idle shutdown for language servers. Verify opening a Python file starts no database, board or AI services. Offline core, no mandatory cloud or default telemetry.

### C · Shared editor and CLI

- [ ] File operations, undo, search/replace across files, syntax highlighting, completion, diagnostics, navigation, debugging with breakpoints, integrated terminal, output, problems and Git. Evaluate Ropey, Tree-sitter, LSP, DAP and alacritty_terminal.
- [ ] One command registry for palette, shortcuts and standalone CLI covering projects, environments, database operations and board builds. Test headless use including remote machines and Raspberry Pi. Restrict secret management to trusted CLI.
- [ ] JSON default and TOML alternative via serde for settings, projects, themes, keybindings and extensions. Consider JSONC. Define conflicts and user/project precedence. Test equivalent files and actionable parse errors.

### D · Secrets and trust

- [ ] Databricks-style scopes. Trusted CLI creates/lists/deletes scopes and puts, lists, rotates and deletes keys via hidden input. Metadata only in lists. No GUI viewer or default plaintext retrieval command. Config stores references such as ${secrets:development/postgres-password}. Verify rotation without source edits.
- [ ] On-demand Rust broker using Windows Credential Manager, macOS Keychain or Linux Secret Service. Plan encrypted headless vault. No plaintext fallback. Audit operations without values, redact output and scan Git changes for leaks.
- [ ] Keep agents and their child processes isolated from developer shell, keyring, secret-bearing environment variables and broker administration. Enforce per-project, per-agent and per-scope grants, expiry, approval and revocation. Deny production by default. Only expose approved operations through a broker that retains credentials.
- [ ] Prefer a Python connection API. Consider raw secrets.get only in explicitly trusted developer runs. Treat agent-edited code as untrusted until reviewed. Test with fake credentials that output, errors, logs, agent context and child processes contain no values and expired grants fail.

### E · Python

- [ ] Discover system Python, venv, Conda/Miniconda/Anaconda, uv, Poetry and pyenv. Allow manual paths, environment creation, package management and per-project selection. Use selected interpreter for pip and support Conda packages. No bundled interpreter.
- [ ] Run, debug, lint and complete against the selected environment. Evaluate Ruff and Pyright. Switch between two environments with different dependencies and verify tool results agree.

### F · SQL

- [ ] PostgreSQL first, SQLite local. Connection manager, remote/local access, TLS, SSH tunnels, schema explorer with tables, views, functions, triggers, procedures and sequences. Evaluate tokio-postgres and SQLx/rusqlite.
- [ ] Multiple tabs, schema completion, execute selection/current statement, cancellation, history, editable grids, CSV/JSON export, transactions and visual plans. Verify rollback, cancellation and export. Label production clearly and use read-only permissions by default. EXPLAIN ANALYZE executes SQL and requires equivalent safeguards.

### G · Embedded

- [ ] C, C++, Arduino sketches, MicroPython and CircuitPython. Board, library, toolchain and firmware managers. Evaluate Arduino CLI, PlatformIO and mpremote. Board selector, port, baud, build, upload, debug, serial monitor and live plotter.
- [ ] Track Arduino Uno, ESP32/ESP8266, Raspberry Pi Pico, STM32 and Nordic nRF52 separately by board and supported runtime. Verify physical upload and serial output separately from compilation. Avoid embedding broker secrets in firmware.

### H · Optional extensions and AI

- [ ] Permission-limited extension API, evaluate WebAssembly. Optional local models and configurable AI providers. Show attached context, file changes, schema access and query permissions. Require grants for writes and execution. Verify disabled modules consume no background processes and agents cannot bypass D.

### I · Release gate

- [ ] Demonstrate board readings → Python ingestion → PostgreSQL → SQL results and plot. Repeat with sample data for hardware-free tests. Verify offline editing, configuration migration, security tests and performance budgets.
- [ ] Package for all target platforms. Confirm name, MIT vs Apache-2.0, dependency licenses, installation docs, contribution guide and supported platform matrix before publication.

### J · Expansion backlog

- [ ] Embedded Rust and probe-rs, additional compatible boards, MySQL/MariaDB then SQL Server and DuckDB. Test each integration independently.
- [ ] Optional external providers including HashiCorp Vault, Azure Key Vault, AWS Secrets Manager, Google Secret Manager and 1Password. Apply D to every provider.

### K · Navigation and code quality

- [x] Expand nested folders, show connector lines and distinguish files from folders. Reveal active files, copy paths, create folders/files and navigate breadcrumbs. Verified 35 nested directories in [tree tests](src/explorer.rs).
- [x] Search paths and file contents recursively on demand. Jump to matching lines. Limit background work and skip generated folders by default.
- [x] Todo Tree — collect TODO and FIXME comments across nested folders in a clickable list. Open the exact line and refresh after edits.
- [x] Path IntelliSense — complete relative import and link paths from the current file. Test nested directories, spaces and platform separators.
- [ ] Prettier — optional per-project format on save for supported languages. Preserve edits and report formatter failures. Use language-specific formatters for Python, SQL and C/C++.
- [ ] ESLint — on-demand JavaScript and TypeScript diagnostics using trusted local configuration. Unload when unused.
- [ ] Error Lens — show configurable inline errors and warnings at the affected line. Link diagnostics to the Problems panel and remove stale messages after edits.
- [ ] Code Spell Checker — optional offline checks for comments, strings and identifier segments. Support project dictionaries and ignored words.

### L · REST client

- [ ] Thunder Client / REST Client-style request editor with method, URL, headers, query parameters and body, plus status, timing and formatted response. Test against a local fixture, including failures and cancellation. Require explicit Send. Use secret references and exclude credentials from logs, history and shared files.

The named tools describe desired functionality. No third-party extension runtime is required. Keep integrations optional and idle until requested.

## Change log

| Date | Decision or event | Impact |
|---|---|---|
| 2026-12-12 | Early Python experiment paused for planning | Retain examples for future tests |
| 2026-12-12 | Lightweight priority moved design toward Rust | Benchmark GUI before commitment |
| 2026-12-12 | JSON preferred, TOML supported, PostgreSQL primary, Python follows user installation | C, E, F |
| 2026-12-12 | CLI secret scopes and agent isolation requested | D gates credentialed integrations |
| 2026-12-12 | Hybrid D and earlier features retained | A–J are in scope across stages |
| 2026-12-12 | Main workspace concept generated in chat | sensor-lab explorer, readings.py active beside report.sql and main.cpp, Results drawer, Python and PostgreSQL status. Static illustration only. Next review database, device and agent states. |
| 2026-12-12 | 1/6 • User requested implementation and tracking | Created main README and feature branch. Chose egui with native glow for a first measurable build. No toolkit comparison yet. Rust 1.88, Cargo.lock generated. |
| 2026-12-12 | 2/6 • Built Rust CLI. Sample Python returned 21.85 °C and SQLite returned four sorted rows. PostgreSQL and board commands need external tools. | [CLI](src/main.rs), [targets](src/tasks.rs) |
| 2026-12-12 | 3/6 • Two tests passed for UTF-8, CRLF, external edits, binary and oversized files. | [Document model and tests](src/document.rs) |
| 2026-12-12 | 4/6 • Linux release opened in Xvfb. Edited a copy of readings.py, saved with Ctrl+S, ran F5 and switched to report.sql. SQLite returned four rows. | [Desktop](src/desktop.rs), [highlighting](src/syntax.rs), [jobs](src/job.rs) |
| 2026-12-12 | 5/6 • Eight tests, lint, release, two GUI runs, PostgreSQL 17 and Uno compilation passed. RAM goal remains open. Hardware untested. | [Test record](docs/verification.md), [CLI tests](tests/cli.rs) |
| 2026-12-12 | 6/6 • Linux archive prepared. User prioritizes speed and low overhead over a fixed RAM limit. Median visible startup 100 ms warm, 77 MiB RSS. | [Setup and shortcuts](README.md), [measurements](docs/verification.md) |
| 2026-12-12 | Packaging 2/3 • Standard hosted runners, seven-day artifacts | Eight tests and Linux package passed. Use report.sql for SQLite. mean.sql uses PostgreSQL syntax. |
| 2026-12-12 | Packaging 3/3 • Windows, Linux and both Mac builds passed | [Hosted run](https://github.com/JaminRam/Spring_ide/actions/runs/49041686793). UI checks remain platform-specific. |
| 2026-12-12 | Navigation 2/4 • Tree, breadcrumbs and project search. Seven requested tools added to K and L. | [Explorer](src/explorer.rs), [screenshot](docs/navigation.png), 11 tests passed. |
| 2026-12-12 | Navigation 3/4 • On-demand clickable TODO and FIXME comments | [Marker tests and explorer](src/explorer.rs). Scans saved text with line-oriented heuristics. |
| 2026-12-12 | Navigation 4/4 • Keyboard commands, go to line, save all, current-tab replace all and read-only Git actions | [Commands](docs/commands.png), [clickable TODO results](docs/tasks.png), 12 local tests. |
| 2026-12-12 | Performance 1/1 • Draw visible explorer rows only. Verified auto-reveal in a 5,001-file folder. | [Benchmark](docs/verification.md#large-explorer-check) |
| 2026-12-12 | Requested tools 2/7 • Workspace-relative path suggestions on typing a slash or Ctrl+Space. | [Completion tests](src/completion.rs), [screenshot](docs/path-completion.png). Verified click insertion and 13 local tests. |

## Maintenance rule

At each session start read this file. After decisions or work update Resume here, stage markers and checkboxes, then append a dated entry with rationale, evidence paths, blockers and next step. Preserve superseded decisions in the log. Keep actual credentials and sensitive output out of this document.
