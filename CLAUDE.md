# Creation Kit

Game-agnostic crates that let players extend LinuxGroove games with creations (Luau and text, tested, checked, shared, remixed), taken out of [Potluck](https://github.com/LinuxGroove/potluck). Read the plan, game-ideas' [infrastructure/creation-kit.md](https://github.com/LinuxGroove/game-ideas/blob/main/infrastructure/creation-kit.md), before adding a crate.

## Commands

```sh
cargo test --workspace
cargo build --target wasm32-unknown-unknown -p ck-text -p ck-net
```

Run the tests before every commit, and Potluck's whole suite (`cargo build --bins` and `cargo test` there, with its `[patch]` pointing at your checkout) before tagging a version Potluck will use.

## Rules

- **Game-agnostic.** Nothing here names voxels, worlds, rounds, phones or any one game. A game passes in what's its own: its API prefix and modules (`ck_runtime::Api`), its types (`ck_check::Types`), its web pages (`ck_net::Site`).
- **Moved, not copied.** A crate is done when a game builds from it and the game's own copy is gone. Keep the code as it was in the game unless it has to change to be generic.
- **Every game moves together.** A change here is ported to every game that uses it in the same piece of work, as the shared Godot add-on rule says for the other games. Games pin a tag, so a change never breaks one until it moves.
- **The API promise lives in the games.** Each game's docs/api.md says what its modules promise; `Api::module` and `version_ok` are how it's kept (minors only add, majors stay).
- **Safety rules are shared.** What younger players can't see or do is the kit's, so every game and market gets the same; a game may be stricter, never looser.
- Match the surrounding code: `##`/`//!` doc comments on modules and anything not obvious, short comments only where the reason isn't obvious. Tests need no window and no network beyond 127.0.0.1.
- Player-facing text is plain, short and US English.

## Releases

Versions are semver tags (`v0.1.0`). A minor adds; a major may change Rust APIs, and each game moves to it in its own PR.

AGPL-3.0-or-later; copyright lines name "The LinuxGroove team".
