# Agent guide for this plugin

This repository is a plugin for [Soulshale](https://github.com/hthoene/soulshale), a Minecraft
Java server. Before you change anything, read the guide
[Building plugins with an AI agent](https://github.com/hthoene/soulshale/blob/dev/docs/plugins-agents.md).
It explains owners and threads, where to look up events and functions, and the rules below
with examples.

## This plugin

- Kind: native (Rust)
- Oldest Soulshale release supported: `v0.1.0-beta.38+mc26.4.1` (the SDK is pinned to it in
  `Cargo.toml`)
- Build: `cargo build --release`; `scripts/package.sh` writes the `.soul` package
- Test: `cargo test` for the logic; on a local server with
  [soulshale-bots](https://github.com/hthoene/soulshale-bots), with soulshale-placeholders installed
  and players in two worlds
- Licences: after every change of `Cargo.lock` or `rust-toolchain.toml` run
  `scripts/third-party-licenses.py` (Python 3) and commit `THIRD_PARTY_LICENSES`;
  `scripts/package.sh` packs it.

## Layout

| Where | What |
|---|---|
| `src/lib.rs` | Start and registration, nothing else |
| `src/config.rs` | Typed settings with defaults and `config-version` |
| `src/logic/` | Rules without SDK calls, unit-tested; knows none of the other parts |
| `src/menus/`, `src/check/`, `src/run/` | Menus on screen, requirements, actions |
| `src/commands/`, `src/events/` | `/soulmenus` and what the plugin listens to |
| `src/storage.rs` | The only module that loads and saves |
| `src/placeholders.rs` | The placeholder API |
| `src/ffi.rs` | The only `unsafe` code: commands added after `load` |
| `menus/`, `config.toml` | Example menus and default config |
| `lang/` | The plugin's own messages; English and German with the same keys |

A new feature gets a file of its own.

## Code rules

- Everything in the repository is in English: code, names, comments, logs, docs, commit messages.
  Translations are the only exception.
- Rust edition 2024; `rust-toolchain.toml` and the SDK tag follow the supported Soulshale release.
- At most 400 lines per file and 80 per function, tests not counted.
- Before handing over: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`,
  `cargo test`.
- No `unwrap`, `expect` or `panic` outside tests. Return errors and log them so that they can be
  understood.
- Never block the server: files, databases and the internet belong in the background. Hold no lock
  of your own across a call into the server.
- No dupes: take items or money first, check that it worked, then give.
- Unit tests for all logic, and a run on a test server.
- Dependencies only when really needed, with a fitting licence, a fixed version and `Cargo.lock` in
  the repository.
- Never: credentials in the code, dead code, copied blocks.

## Rules of the platform

- **Look it up, don't guess.** Check every API in the SDK source or `cargo doc --open`; do not
  assume a Paper API exists.
- **No main thread.** Callbacks run on the owner of their subject with a context valid only
  during the call. Never block in a callback; files go to `scheduler::run_async`, and back to the
  game with `scheduler::run_on`.
- **No panics on input.** Check lengths and ranges of everything from players, commands, configs
  and files.
- **Menus stay closed boxes.** Cancel every click, drag and recipe book click while a menu is open.
- **Fail closed.** What cannot be read or answered is not met and does not run.
- **Texts.** Menu texts come from the menu files, messages from `lang/`; `[messages]` in
  `config.toml` replaces some of them. Never put a player name into a console command of an
  example, use the UUID.
- **Least rights.** Permission nodes with safe defaults; register only `soulmenus.*` nodes.
- **Compatibility.** SemVer for the plugin, a changelog entry per release; keep the SDK pinned to
  the oldest supported Soulshale release. Keep the format of menu files, the commands, permissions
  and config keys.
- **Keep the docs true.** README: commands, permissions, config keys, placeholders, supported
  Soulshale versions. `docs/MENUS.md`: everything a menu file can hold.

## Before a release

Run the checklist in
[Before publishing](https://github.com/hthoene/soulshale/blob/dev/docs/plugins-agents.md#10-before-publishing).
To list the plugin on [soulshale.org/plugins](https://soulshale.org/plugins): public GitHub
repository, topic `soulshale-plugin`, a short description.
