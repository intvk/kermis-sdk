# Kermis SDK

Write Minecraft minigames in Rust for [Kermis](https://discord.gg/dHVWq5WEDE), a small Minecraft Java network. Players join with the vanilla
client. A game is one file, `name.kermis`: a WebAssembly component that runs in a sandbox and sees nothing but its room.

## Make a game

You need Linux on x86-64, [Rust](https://rustup.rs) and Minecraft Java Edition 26.4.1.

1. Take `cargo-kermis` from the [latest release](https://github.com/intvk/kermis-sdk/releases/latest) and put it where cargo looks:

   ```sh
   tar xzf cargo-kermis-x86_64-linux.tar.gz
   install cargo-kermis/cargo-kermis ~/.cargo/bin/
   ```

2. Start a game. It already plays: a round of running for gold blocks.

   ```sh
   cargo kermis setup
   cargo kermis new my_game
   cd my_game
   cargo kermis run
   ```

3. Join `127.0.0.1` with Minecraft, under any name. A bot is there as the second player. Save a file, and the game is built again.
4. `cargo kermis test` runs the game's tests and the check an upload goes through; `cargo kermis build` writes the file to upload.

The game is `src/lib.rs`, and `AGENTS.md` beside it says how games are written, to a person or a model.
`cargo doc -p kermis-sdk --open` in the game's folder has the whole SDK: start at `GameSetup`, `Room`, `Phase`, `Rules`, `Event`.
[`example`](example) is what `cargo kermis new` makes.

## Upload it

Uploads through the Kermis Discord are not open yet. When they are, `/game upload` takes the file from `cargo kermis build`: you try the
draft in a room of your own, send it to the staff with `/game submit`, and it is open to everybody once they approve it. What they look for
is in [RULES.md](RULES.md).

## What is here

- `crates/sdk`: `kermis-sdk`, all a game may use. `crates/lang`: texts in the players' languages, which it stands on.
- `example`: a small game with its tests.

This repository is written out of Kermis's own, which is closed, at every release. Comments that name `docs/`, `tools/` or another crate
mean files there. Issues are welcome; a change is made there and comes here with the next release.

## Licence

The SDK and the example are under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your choice; your game is yours. `cargo-kermis` in the
releases is a program without its source, free to use and to pass on unchanged; the licences of what it is built from are packed with it.
`crates/lang/tests/cldr` is data of Unicode's CLDR, for a test, under [its own licence](crates/lang/tests/cldr/LICENSE).

Not an official Minecraft product. Not approved by or associated with Mojang or Microsoft.
