# Gloss

Live job-search listings app, built to evaluate [Topcoat](https://github.com/tokio-rs/topcoat) — the batteries-included Rust web framework from the tokio-rs team — and [Toasty](https://github.com/tokio-rs/toasty), its sibling async ORM.

Data source: [Arbeitnow Job Board API](https://www.arbeitnow.com/api/job-board-api) (free, no auth, updated hourly).

## Features

- Live search shard filtering job listings (title, company, location)
- Remote-only filter
- "Load more" pagination across upstream API pages
- Description snippets (HTML stripped, entities decoded)
- Empty/error states
- Saved-jobs dashboard with per-session persistence (Toasty + SQLite) and application-status tracking

## Development

```
cargo build
cargo test
```

Run the dev server with hot reload via `topcoat dev` (needs `cargo install topcoat-cli`), or `cargo run` directly. Note: `topcoat dev` holds a lock on the compiled binary on Windows — stop it before running a plain `cargo build`, or you'll get an "Access is denied" error removing the old `.exe`.

CI runs fmt, clippy, build, test, `cargo audit`, and `cargo tarpaulin` coverage on every push and PR.

## Topcoat findings

Topcoat is brand new (v0.4.0 as of this writing) and explicitly experimental. Building a real two-page, session-aware app against it surfaced several confirmed limitations — recorded here since they weren't documented anywhere else at the time.

### Confirmed bugs

- **A `:checked`-bound checkbox breaks the entire client reactive runtime.** Binding a `bool` signal to a checkbox via `:checked` + `@change`/`@input` doesn't just fail silently — after one interaction, *all* reactivity on the page stops working, including unrelated text inputs that worked fine before. Reproduced repeatedly, with and without a page reload in between. Worked around by using a `<select>` bound via `:value` instead (the same mechanism proven to work for text search), converting the string value to a bool server-side.
- **`#[layout]` fails to compile when wrapping more than one `#[page]`.** Nesting two or more `#[page]` routes under a single `#[layout]` produces `expected Result<View, Error>, found Pin<Box<dyn Future<...>>>` — reproduced identically whether routes are found via `.discover()` or registered explicitly via `.layout()/.page()/.route()`. Topcoat's own `tailwind` example only has one page, so it never exercises this path. Workaround: don't use `#[layout]` with more than one page; duplicate the `<head>`/shell markup per page instead (or factor shared bits into a plain `#[component]`, not a `#[layout]`).
- **Tailwind's generated stylesheet asset fails to resolve at runtime**, even in a minimal single-call-site setup: `build.rs` correctly runs the Tailwind CLI and produces correct CSS (verified by inspecting the file directly — it has every class we used), but `AssetBundle::load()` never registers it (confirmed via `target/assets/manifest.toml`, which only ever lists the runtime JS bundle, never the CSS). Result: `topcoat::tailwind::stylesheet!()` panics ("failed to resolve asset ... in app context's asset bundle") on every request. Unresolved — we reverted the Tailwind integration rather than ship broken styling.
- **`toasty::Db::push_schema()` isn't idempotent.** It always issues `CREATE TABLE`, so any restart against an existing SQLite file panics with "table already exists" unless the app catches and ignores that specific error itself (this is actually documented behavior — "For a database that already has data, use migrations instead" — just easy to miss).

### Confirmed absent (not just undocumented)

- **No client-side debounce/timer primitive.** Event-closure bodies (`@input=$(...)`, `@click=$(...)`) are parsed by a restricted grammar that only accepts single-identifier call paths, and the callee must implement a `Surrogated` trait — in practice this means signal methods (`.get()`/`.set()`) and `#[procedure]` (server round-trip) calls only. A plain async helper wrapping `gloo-timers` compiles for native but the macro rejects even a bare `fn(f64)` call with a trait-bound error (`Surrogated` not implemented). There's no way to delay a signal update on the client without a server round-trip, which defeats the purpose of debouncing.
- **No WebSocket/SSE support** as of v0.4.0 — confirmed via `docs.rs`, both are listed under "Roadmap." The `tungstenite`/`tokio-tungstenite` dependencies visible in Topcoat's own `Cargo.toml` are internal dev-server hot-reload plumbing, not an app-facing API.

### Data-source gotcha (not a Topcoat issue)

- **Arbeitnow's own `?search=` query param doesn't filter results** — querying it directly with different terms returns the identical unfiltered top-100 listings every time (verified with `curl`). We fetch the page(s) and filter client-side in Rust instead.

### What worked well

- `#[shard]` server-driven re-rendering, `:value`-bound signals on text inputs and selects, `#[procedure]` round-trips, sessions (`topcoat::session`), cookies, and Toasty's query builder (`filter_by_*`, `create!`, `update!`) all worked exactly as documented, first try, once the real syntax was confirmed against source.
