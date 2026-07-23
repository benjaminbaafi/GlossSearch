# Gloss

Live job-search listings app, built to evaluate [Topcoat](https://github.com/tokio-rs/topcoat) — the batteries-included Rust web framework from the tokio-rs team.

Data source: [Arbeitnow Job Board API](https://www.arbeitnow.com/api/job-board-api) (free, no auth, updated hourly).

## Goal

Exercise Topcoat's distinctive features end-to-end:

- File-based routing
- Server components with direct data access
- Client-side signals for local interactivity
- `#[shard]` for server-driven partial re-renders (live search results)

## Development

```
cargo build
cargo test
```

CI runs fmt, clippy, build, test, `cargo audit`, and `cargo tarpaulin` coverage on every push and PR.
