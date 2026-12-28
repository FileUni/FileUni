# FileUni

FileUni is a free and open source modular file platform. This single repository contains everything: the Rust backend, the web frontend, the official website, the documentation site, the online demo, shared UI code, and CI.

Repository: https://github.com/FileUni/FileUni
License: AGPL-3.0

## Project Structure

```text
FileUni/
├── apps/
│   ├── cli/                  CLI application entry
│   ├── gui/                  Tauri GUI application entry
│   └── integration-tests/    Black-box integration tests and shared harness
├── crates/                   Rust business crates
├── frontends/                Web frontend (Astro + React)
├── OfficialSite/             Official website
├── OfficialSiteDocs/         Documentation site
├── OfficialDemo/             Cloudflare demo built from frontends + mock backend
├── ts_shared/                Shared UI package, used through local file dependencies
├── fileuni-extensions/       Plugin examples
├── script/                   Build, packaging, and release scripts
├── .github/workflows/        CI and release workflows
├── Cargo.toml                Rust workspace root
└── AGENTS.md                 Development guidelines
```

## Build

Backend:

```bash
cd frontends && bun install && bun run build
cargo build -p fileuni
```

The frontend build output in `frontends/dist` is embedded into the backend binary, so build the frontend first.

Development environment is provided by `flake.nix` (Nix devShell) with Rust and Bun toolchains.

## License

AGPL-3.0. See [LICENSE](LICENSE).
