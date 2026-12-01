# RepoBar's Rust CLI

`repobar-rs` ports five read-only GitHub queries from the Swift CLI for use in
terminals, scripts, and coding agents. It uses the GitHub.com REST API. The macOS
menu bar app, Swift CLI, and their settings are available through the original
RepoBar install.

## Install

Run this from the RepoBar checkout using a current stable Rust toolchain.

```sh
cargo install --locked --path rust-cli
```

The default install directory is `~/.cargo/bin`. If your local tools are on
`~/.local/bin`, pass `--root ~/.local` to the install command.

## Read GitHub status

```sh
repobar-rs repo steipete/RepoBar --public
repobar-rs pulls steipete/RepoBar --public --limit 5 --json
repobar-rs issues OWNER/REPO --limit 5
repobar-rs ci OWNER/REPO --sha FULL_COMMIT_SHA --json
repobar-rs releases steipete/RepoBar --public --limit 3
```

- `repo` reports visibility, default branch, last push, stars, and the combined
  open issue and PR count from GitHub.
- `pulls` and `issues` show open work, ordered by most recently updated. The
  issues command filters PRs from GitHub's mixed results and scans at most 10
  pages of 100 entries. It exits with an error if that scan limit prevents it
  from determining the requested results.
- `ci` shows GitHub Actions workflow runs with their branch, head commit,
  status, conclusion, and URL. Use `--sha` with a full 40-character SHA to
  query an exact commit. A run can have a null conclusion while it is pending.
- `releases` reports releases and marks visible prereleases and drafts.

List commands default to 20 results and accept `--limit` from 1 to 100. The
default output is a readable summary. `--json` returns a JSON object. Lists
have `repo`, `count`, and an array named `pulls`, `issues`, `runs`, or
`releases`. `count` is the number of items returned by the command. The
Rust JSON objects have their own schema.

## Authentication and limits

The default invokes `gh api --hostname github.com --cache 5m` using the first
`gh` on `PATH`. It uses the existing GitHub CLI credentials and respects a
wrapper's exit 75 when the shared API budget is on hold. Use a budget-aware
wrapper on `PATH` if required by your environment.

For intentionally public lookups, `--public` uses anonymous HTTPS without
reading GitHub CLI credentials. Anonymous GitHub API limits apply. An
authenticated request failure is reported to the caller. Select `--public`
explicitly when an anonymous query is appropriate.

## Development

```sh
cargo fmt --manifest-path rust-cli/Cargo.toml --check
cargo clippy --manifest-path rust-cli/Cargo.toml --locked --all-targets -- -D warnings
cargo test --manifest-path rust-cli/Cargo.toml --locked
```
