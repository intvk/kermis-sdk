# Gold Rush: a game for Kermis

A Minecraft minigame in Rust against `kermis-sdk`, played by vanilla clients. It is built as one `.kermis` file and uploaded
through the Kermis Discord.

- `cargo kermis run`: host it on 127.0.0.1 and join with Minecraft; built again on every save. `--bots 3` for more players.
- `cargo kermis test`: the tests in `tests/`, then the check an upload goes through.
- `cargo kermis build`: the file for `/game upload`, in `target/kermis/`.
- `cargo doc -p kermis-sdk --open`: all of the SDK. Start at `GameSetup`, `Room`, `Phase`, `Rules`, `Event`.

## How a game is made
- `open` says what the game is: its lobby, its texts, its settings, and what starts it (`on_start`).
- The rest is phases. A `Phase` handles one `Event` after another and answers `Next::Stay`, `Next::to(phase)` or `Next::end(ending)`.
  What a phase remembers is in its struct and gone with it.
- Everything done to the world or the players goes through `Room`. 20 ticks are a second.
- `Rules` say what players may do in a phase: break, place, fight, fall.
- Timers belong to a phase: `room.after(Secs(3), Timer::X)`, `room.every(Ticks(1), Timer::Y)`, and come as `Event::Timer`.
- Randomness is the room's: `room.random_below(n)`, `room.shuffle(&mut list)`.

## What to keep to
- `name` in `game.toml` is the game's id, is what `g.id` says, and stays for good. The numbers of players there are the lobby's.
- Texts are never in the code: `lang/<language>.json`, keys `kermis.game.gold_rush.*`, used by `tr!`. `lang/en.json` is
  required, and is shown for a line or a file another language lacks. A new language is a new file (`lang/pt_br.json`) and no
  code, and may be one the network does not speak yet. A game open to everybody has every language the network speaks:
  `cargo kermis build` says which it lacks.
- A line with a number has a form for each case, picked by `count`: `key#one` and `key#other` in English, `#one`, `#few`,
  `#many` and `#other` in Russian (CLDR's plural forms). `#other` is always there.
- No files, network, clock, threads or `std::time`: a game has none, and the check refuses it.
- One tick has 50 ms at the very most and some 5 on average, and 64 MiB of memory. A game that is over them, or panics,
  starts over from its lobby.
- An uploaded game has no resource pack of its own: vanilla's blocks, items and sounds.
- A changed game needs a new `version` in `game.toml` to be uploaded again.

## Before `/game submit`
An uploaded game is a draft that its author and the staff can play. To be opened to everybody it is played by the staff, who look for
this (`RULES.md` in the SDK's repository has all of it):
- Every language of the network, whole. The game explains itself, always comes to an end, and works with the fewest players it allows.
- It never asks for a password or personal data and does not pose as Kermis. No ads, links, sales, gambling for money or adult content.
- No hidden advantage for anybody. Code, maps and names of others only with their permission.
