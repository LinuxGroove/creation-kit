# Creation Kit

The pieces that let players **extend the games they play**: make something in a small folder of Luau and text, test it, check it, share it by a code, remix someone else's. They come out of [Potluck](https://github.com/LinuxGroove/potluck), where everything in the world is a creation, so other LinuxGroove games can have creations too, starting with Dinner Bell. Each game keeps its own API, its own kinds of creation and its own market.

The plan this follows is [infrastructure/creation-kit.md](https://github.com/LinuxGroove/game-ideas/blob/main/infrastructure/creation-kit.md) in game-ideas.

## Crates

| Crate | What it is |
|---|---|
| `ck-text` | The word filter (`Words`: hide or find listed words, folding look-alike spellings) and `tidy` for a line of text, with the list every game starts from |
| `ck-net` | One port for a game's WebSocket and its web pages (status page, `/status.json`, files such as a page for phones), over TCP or TLS; connecting, natively or in the browser |
| `ck-runtime` | What every creation sandbox has: the game's versioned API (`Api`) checked at `require`, the creation's own files, `print`, locking the sandbox down, time slices, readable errors |
| `ck-check` | Type checking creations with Luau's own checker, against the game's types file, keeping only the four kinds of finding it's sure of, in plain words |

More come as games need them (the creation format and its checks, creation tests, the dev bridge, the market): see the plan.

## Using it

Games depend on a tagged version:

```toml
ck-runtime = { git = "https://github.com/LinuxGroove/creation-kit", tag = "v0.1.0" }
```

## Commands

```sh
cargo test --workspace          # every crate's tests
cargo build --target wasm32-unknown-unknown -p ck-text -p ck-net   # what a browser build uses
```

## License

AGPL-3.0-or-later, like Potluck. Copyright the LinuxGroove team.
