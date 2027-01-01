# FileUni Project Rules

Rust (edition 2024, Axum 0.8, Tauri 2.10, SeaORM 1.1) plus Bun, Astro, React, and shadcn/ui in one repository: backend, frontend, official site, documentation site, demo, and shared components.

## Layout

- `apps/cli`: CLI entry. `apps/gui`: Tauri GUI entry. `apps/integration-tests`: black-box integration tests shared by CI and local runs.
- `crates/fileuni-lib`: main library, router handlers, and init. `crates/yh-filemanager-vfs-storage-hub`: VFS core and file path safety boundary.
- `frontends/`: single Bun + Astro + React frontend; one dist serves the WebUI and the Tauri launcher.
- `OfficialSite/`: official website. `OfficialSiteDocs/`: documentation site. `OfficialDemo/`: Cloudflare demo reusing `frontends/` with a mock backend; writes are read-only by default.
- `ts_shared/`: shared components used by the frontend and sites through a local `file:` dependency.
- `fileuni-extensions/`: plugin examples. Plugin base: `crates/yh-extension-manager-v2`.
- `script/`: build and release scripts. `_TmpData/`: test data, test databases, and test configs.

## Build

- Build only through `./script/build.sh [target] [--release|--debug] [--skip-frontend]`. Default target is `aarch64-unknown-linux-musl`, default profile is release. The script builds the frontend first, then cross-compiles with zig (`zig cc`/`zig c++`/`zig ar` wrappers it generates under `target/`). Do not hand-assemble cross-compile commands or compiler wrappers.
- Rust is nightly only, pinned to `nightly-2027-01-01` in the script. No stable toolchain, no `rustup update` to chase new versions.

## Commands That Do Not Exit

- `vite build` and `typesafe-i18n` keep running after finishing. Never pipe them into `tail` or `head`; use `timeout` or redirect to a file. Manual `typesafe-i18n` calls need `--no-watch`.

## Configuration

- Config comes only from `config.yml`, `config.yaml`, or `config.lua` (exactly one of them; `config.toml` is no longer supported). No environment variable injection.
- `yh-config-macros`, `yh-config-infra`, and `yh-config-aggregator` aggregate module `config.rs` files automatically. Never assemble config manually in `init.rs`.
- Business parameters live in each module's `config.rs`. Config structs match the runtime config file exactly, with no defaults.
- A missing config file is created as an example config. Missing, empty, zero, null, or mistyped values stop startup, with each problem listed in the log.
- Config loads only at startup. No hot reload; changes take effect after a backend restart, and the UI must say so.
- The runtime directory is `-R/--runtime-dir` everywhere, including service install and OpenWrt packaging.
- The default administrator is created only when the `yh_users` table does not exist. Admin recovery goes through the CLI `reset-admin` command or the GUI launcher.
- `ConfigQuickSettingsModal.tsx` is the single source of config advice logic; inline panels reuse it, never copy it.

## Rust

- Files under 500 lines preferred; split over 800; mandatory split over 1000. `lib.rs` and `mod.rs` only export.
- Prefer borrowing, iterators, pattern matching, `if let`, and `let else`. `.clone()` is a smell; prefer borrowing, ownership transfer, `Cow`, `Arc`, or `Rc`.
- Parameters prefer `&str`, `&Path`, and slices. Use `String` or `PathBuf` only where ownership is required.
- No `unwrap` or `expect` anywhere. API errors use the `yh-response` `ErrorCode` enum through `AppError`. Error codes generate frontend types with ts-rs.
- Database access uses the SeaORM query builder, no raw SQL. Table prefix `yh_`. No N+1; index high-frequency fields; keep transactions small.
- APIs are RESTful with `utoipa` and `yh_response::Resp<T>`, returning `Result<impl IntoResponse, AppError>`. Admin endpoints use the `/admin/` prefix.
- File path validation and protected-directory rules go through the VFS only.
- `yh-user-center` and `yh-file-manager-serv-sftp` pin `rand = "0.8"`; elsewhere prefer `0.9`. Prefer pure Rust dependencies.

## Frontend

- `frontends/` is Astro SSG embedded into the Rust binary. `OfficialSite/`, `OfficialSiteDocs/`, and `OfficialDemo/` are Cloudflare projects. Frontend changes pass `bun run verify` in each project root before acceptance.
- No `any` or loose assertions. Respect `exactOptionalPropertyTypes`: omit optional fields instead of passing `undefined`.
- API types come from `bun run gen-api`. Requests go through `openapi-fetch` and `frontends/src/lib/api.ts`.
- Routes bind to `#path`, `#preview`, `#recent`, and `#trash`. No second routing source of truth.
- `Esc` closes modals through `useEscapeToCloseTopLayer`. Messages use `useMsgBox` and toast. Font at least 14px, buttons at least 32px, clickable icons at least 24px.
- Sensitive inputs reuse `@fileuni/ts-shared/password-fields`; shared form atoms live in `@fileuni/ts-shared/form-fields`. Reusable UI across projects goes into `ts_shared/`.
- Visible copy lives only in typed TypeScript dictionaries under each project's `src/i18n/`. No JSON dictionaries, no inline locale maps, no string-concatenated translations. Every language matches the English shape at compile time; no English fallback for supported languages.
- `OfficialSite/` and `OfficialSiteDocs/` render the target language on the server. Public pages use path-based languages; signed-in user and admin pages use hash-based languages.
- Copy serves the user's task, state, and result only. No implementation details, developer terms, test steps, or progress notes in user-facing text.
- Caches go through one manager: localStorage for small keys, IndexedDB for large objects.

## Tests

- Integration tests are risk-driven black-box tests over core lifecycles: login, password change, file list, upload, download, delete, recycle bin.
- Tests start the real `fileuni` process and use real HTTP, WebDAV, SFTP, FTP, S3, and Nextcloud protocols. No mock services on core paths.
- Shared test base lives in `apps/integration-tests/tests/common/`, never in `apps/cli/tests/`.
