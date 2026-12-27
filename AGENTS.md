# General Development Rules

## Language and Documents

- Code identifiers, constants, logs, error messages, API fields, documents, and commit messages use English. Commit messages follow `type(scope): subject`.
- Code carries no comments at all, including doc comments and license headers. Third-party license headers stay.
- Do not change any `AGENTS.md` without the user's explicit consent.
- A document should be understood in one read. One rule per bullet. Write only current rules, never history or plans.
- State each fact in one place. Established terms and project names are not explained or renamed.
- Documents match the code: fields, config keys, numbers, and file names are checked against the code.
- Project-specific rules live in [AGENTS_This.md](AGENTS_This.md).

## Code Structure and Quality

- Keep a file under 1000 lines where possible; split files over 1500 lines. Export files hold no business logic.
- Do not bypass checks or hide problems with disable comments, allow attributes, or underscore prefixes.
- Prefer a flat directory structure unless the user asks otherwise.
- When a requirement changes, implement the new scheme in one step and remove the old scheme. No transition layers or old/new compatibility unless the user explicitly asks.

## Rust

- Production code does not use `unwrap` or `expect` to hide errors. Handle errors explicitly.
- Async code uses Tokio. No synchronous I/O or `thread::sleep` in async contexts; use `spawn_blocking` for CPU-heavy work. Never hold a lock guard across `.await`.
- Async tasks have timeouts and cancellation. Reduce unnecessary `mut` and `.clone()`; prefer borrowing.
- Use `checked_*` or `saturating_*` where overflow is possible. Prefer the ORM query builder; parameterized SQL only where the ORM cannot express the query. No N+1 queries; index high-frequency filter fields.
- Acceptance requires `cargo clippy -- -D warnings` with warnings actually fixed.

## TypeScript

- No `any`, no `@ts-ignore`, no unnecessary non-null assertions. Use `import type` for type imports.
- Validate external input and do not swallow errors. Follow each workspace's typecheck, lint, and build commands.

## Other Rules

- Use UTC in logs, APIs, and databases. Frontends convert for display.
- For commands that may keep running, redirect logs to a file and check the log for completion. Do not pipe build or codegen commands into `head` or `tail`.
- Build outputs go to `/tmp` or the repository `dist/` directories, never polluting the Git worktree.
