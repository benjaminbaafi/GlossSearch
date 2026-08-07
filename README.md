# Gloss

Live job-search listings app, built to evaluate [Topcoat](https://github.com/tokio-rs/topcoat) — the batteries-included Rust web framework from the tokio-rs team — and [Toasty](https://github.com/tokio-rs/toasty), its sibling async ORM.

Data source: [Arbeitnow Job Board API](https://www.arbeitnow.com/api/job-board-api) (free, no auth, updated hourly).

Currently tracking Topcoat **0.5.0** and Toasty **0.9.0**.

## Features

- Live search shard filtering job listings (title, company, location)
- Remote-only filter
- "Load more" pagination across upstream API pages
- Description snippets (HTML stripped, entities decoded)
- Empty/error states
- Tailwind styling via a shared `#[layout]`
- Saved-jobs dashboard with per-session persistence (Toasty + SQLite) and application-status tracking

## Development

```
cargo build
cargo test
```

Run the dev server with hot reload via `topcoat dev` (needs `cargo install topcoat-cli`), or `cargo run` directly. Note: `topcoat dev` holds a lock on the compiled binary on Windows — stop it before running a plain `cargo build`, or you'll get an "Access is denied" error removing the old `.exe`.

CI runs fmt, clippy, build, test, `cargo audit`, and `cargo tarpaulin` coverage on every push and PR.

## Topcoat findings

Topcoat is brand new and explicitly experimental. Building a real two-page, session-aware app against it surfaced several confirmed limitations — recorded here since they weren't documented anywhere else at the time. Findings are dated by the version they were confirmed against; several were fixed in the jump from 0.4.0 → 0.5.0, re-verified directly rather than trusted from the changelog.

### Fixed in 0.5.0 (confirmed by re-test)

- **`#[layout]` wrapping more than one `#[page]` now compiles and renders correctly.** On 0.4.0 this failed with `expected Result<View, Error>, found Pin<Box<dyn Future<...>>>`. Re-tested on 0.5.0 with our actual two-page app (not just a toy repro): compiles clean, and `curl` against both `/` and `/dashboard` confirms both render through the shared layout with the correct `<head>`. Matches the changelog's "Layouts now receive rendered `Result` instead of `Slot` futures."
- **Tailwind's generated stylesheet asset now resolves at runtime.** On 0.4.0, `topcoat::tailwind::stylesheet!()` panicked ("failed to resolve asset ... in app context's asset bundle") on every request, even though `build.rs` correctly generated the CSS on disk — `AssetBundle::load()` just never registered it. Re-tested on 0.5.0: `curl` confirms the `<link>` tag renders, the CSS asset serves `200`, and it contains our actual utility classes. Full styling is back in the app.
- **WebSocket and SSE support landed** (`topcoat::datastar`, per the 0.5.0 changelog) — previously confirmed absent via `docs.rs`'s "Roadmap" section on 0.4.0. Not yet integrated into Gloss.

### Still open / unverified

- **The `:checked`-bound checkbox bug is unverified on 0.5.0.** On 0.4.0 it was reproducible and severe: after one interaction with a `:checked`-bound checkbox, *all* client reactivity broke, including unrelated text inputs. This is a browser/JS runtime bug, not a compile-time one, so re-confirming it needs an actual browser — unavailable in the session where the 0.5.0 upgrade happened. The working `<select>`-based workaround (bound via `:value`, same mechanism proven reliable for text search) is left in place rather than risk reintroducing it unverified.
- **`toasty::Db::push_schema()` is still not idempotent** as of Toasty 0.9.0 — no changelog entry across 0.6.0–0.9.0 mentions it. It always issues `CREATE TABLE`, so a restart against an existing SQLite file panics with "table already exists" unless the app catches and ignores that specific error itself. This is documented, intended behavior ("For a database that already has data, use migrations instead"), not a bug — just easy to miss.
- **No client-side debounce/timer primitive**, last confirmed on 0.4.0. Event-closure bodies (`@input=$(...)`, `@click=$(...)`) are parsed by a restricted grammar that only accepts single-identifier call paths, and the callee must implement a `Surrogated` trait — in practice, signal methods and `#[procedure]` (server round-trip) calls only. Not re-tested on 0.5.0; the new signal shorthands (`toggle`, `increment`, `decrement`, `push_str`) don't appear to add a timer/delay primitive based on the changelog, but this wasn't directly re-verified.

### Data-source gotcha (not a Topcoat issue)

- **Arbeitnow's own `?search=` query param doesn't filter results** — querying it directly with different terms returns the identical unfiltered top-100 listings every time (verified with `curl`). We fetch the page(s) and filter client-side in Rust instead.

### API churn between 0.4.0 → 0.5.0

Not bugs, just breaking changes worth knowing about if you're upgrading an existing Topcoat app:

- `router::Form` → `router::content::Form`
- `router::{SeeOther, see_other}` → `router::error::{SeeOther, see_other}`
- `session::Config` → `session::SessionConfig`
- The reference examples switched `#[path_param(error = ...)] struct Foo(u64);` to a `path_param!(foo: u64, error = ...)` macro form, but the old attribute-macro form still compiles and works — we kept it rather than chase the new macro's import path.
- `topcoat-tailwind` briefly failed to resolve via `cargo build` even after `topcoat` itself updated to 0.5.0 on crates.io — `cargo update` fixed it (stale local index).

### What worked well

- `#[shard]` server-driven re-rendering, `:value`-bound signals on text inputs and selects, `#[procedure]` round-trips, sessions (`topcoat::session`), cookies, and Toasty's query builder (`filter_by_*`, `create!`, `update!`) all worked exactly as documented, first try, once the real syntax was confirmed against source.
