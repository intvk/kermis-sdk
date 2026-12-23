//! The guest side of `wit/game.wit`: a game built as a WASM component, with
//! this SDK in it, for a room that has the game from a file. Only in a build
//! for `wasm32`; a native game links none of it.
//!
//! A game has one line for it, [`game!`](crate::game), and says nothing of
//! WASM otherwise: [`Game`] runs here as it runs in a room it is linked
//! into, on a [`Host`](crate::Host) whose every method is a call into the
//! room (`guest/calls.rs`). The room's own calls on the game are the
//! component's exports, which this file implements.
//!
//! There is no WASI. What `std` would ask of a system is not there: a clock
//! or a file panics, and a `HashMap` has the same order in every run. A
//! panic ends the game, as the room sees it: the message is handed over
//! first ([`bindings::kermis::game::room::panicked`]).

mod calls;
mod convert;

use std::cell::RefCell;

use kermis_lang::Lang;

use crate::{Game, GameSetup, PlayerId};
use bindings::exports::kermis::game::minigame;
use bindings::kermis::game::{room, types};
use calls::Outside;

/// What `wit-bindgen` makes of `wit/game.wit`.
#[allow(missing_docs, clippy::all)]
#[doc(hidden)]
pub mod bindings {
    wit_bindgen::generate!({
        path: "wit",
        world: "game",
        runtime_path: "::kermis_sdk::guest::rt",
        default_bindings_module: "::kermis_sdk::guest::bindings",
        export_macro_name: "export_game",
        pub_export_macro: true,
    });
}

#[doc(hidden)]
pub use wit_bindgen::rt;

/// A game's entry point, as [`game!`](crate::game) hands it over.
#[doc(hidden)]
pub trait Opens {
    fn open(setup: &mut GameSetup);
}

/// The game of this component: there is one, opened once.
struct Playing {
    game: Game,
    host: Outside,
}

thread_local! {
    static PLAYING: RefCell<Option<Playing>> = const { RefCell::new(None) };
}

fn playing<T>(act: impl FnOnce(&mut Playing) -> T) -> T {
    PLAYING.with_borrow_mut(|playing| act(playing.as_mut().expect("the room opens the game first")))
}

impl<T: Opens> minigame::Guest for T {
    fn open(seed: u64, languages: Vec<minigame::Language>) -> Result<minigame::Opened, String> {
        std::panic::set_hook(Box::new(|info| room::panicked(&info.to_string())));
        let strings = speak(languages)?;
        let mut notes = Vec::new();
        let game = Game::new(
            |setup| {
                T::open(setup);
                setup.strings(&strings);
            },
            seed,
        );
        if let Some(error) = game.strings_error().or(game.settings_error()) {
            return Err(error.to_string());
        }
        if !game.hidden_vanilla_hud().is_empty() {
            notes.push("it hides parts of the HUD, which needs a resource pack of its own: they stay".to_string());
        }
        if !game.pack_files().is_empty() {
            notes.push("it has files for the resource pack, which an uploaded game has not: left out".to_string());
        }
        let lobby = game.lobby();
        let opened = minigame::Opened {
            id: game.id().map(str::to_string),
            min_players: lobby.min_players,
            max_players: lobby.max_players,
            countdown: lobby.countdown.0,
            arenas: game.arenas().iter().map(|(name, _)| name.clone()).collect(),
            room_menu: game.has_room_menu(),
            notes,
        };
        PLAYING.set(Some(Playing { game, host: Outside::default() }));
        Ok(opened)
    }

    fn offer_games(games: Vec<types::GameTitle>) {
        let games = games.into_iter().map(convert::game_title).collect();
        playing(|playing| playing.game.offer_games(games));
    }

    fn without_showcase() {
        playing(|playing| playing.game.without_showcase());
    }

    fn commands() -> Vec<minigame::Command> {
        playing(|playing| {
            let game = &playing.game;
            let command = |command: &crate::Command| minigame::Command {
                name: command.name.clone(),
                description: Lang::all().map(|lang| game.text(lang, &command.description)).collect(),
                perm: match command.perm {
                    crate::Perm::Everyone => minigame::Perm::Everyone,
                    crate::Perm::Owner => minigame::Perm::Owner,
                },
                choices: command.choices.clone(),
            };
            game.commands().iter().map(command).collect()
        })
    }

    fn set_own_modes(modes: Option<types::OwnModes>) -> Vec<String> {
        playing(|playing| playing.game.set_own_modes(modes.map(convert::own_modes)))
    }

    fn configure(settings: types::StartSettings) -> Vec<String> {
        playing(|playing| playing.game.configure(&convert::given_settings(settings)))
    }

    fn set_owner(owner: Option<u32>) {
        playing(|playing| playing.game.set_owner(owner.map(PlayerId::from_raw)));
    }

    fn set_entry(entry: Option<types::Entry>) {
        playing(|playing| playing.game.set_entry(entry.map(convert::entry)));
    }

    fn entry_refused(player: u32, why: types::Words) -> bool {
        playing(|playing| playing.game.entry_refused(PlayerId::from_raw(player), &convert::text(why)))
    }

    fn own_mode_answered(player: u32, answer: types::OwnModeAnswer) -> bool {
        let answer = convert::own_mode_answer(answer);
        playing(|playing| playing.game.own_mode_answered(PlayerId::from_raw(player), &answer))
    }

    fn get_state() -> minigame::State {
        playing(|playing| state(&playing.game))
    }

    fn tick(events: Vec<types::Event>) -> minigame::Ticked {
        playing(|playing| {
            let events: Vec<_> = events.into_iter().map(|event| convert::event(event, &mut playing.host)).collect();
            let cancelled = playing.game.tick(&mut playing.host, &events);
            let cancelled = cancelled.into_iter().map(|index| index as u32).collect();
            minigame::Ticked { cancelled, state: state(&playing.game) }
        })
    }
}

/// Speak the room's languages from here on, with its files; the game's own
/// are the answer. What is read is kept for as long as the component, which is
/// as long as the game.
fn speak(languages: Vec<minigame::Language>) -> Result<Vec<(&'static str, &'static str)>, String> {
    let (mut spoken, mut sdk, mut game) = (Vec::new(), Vec::new(), Vec::new());
    for minigame::Language { code, plurals, sdk_lines, game_lines } in languages {
        let code: &'static str = code.leak();
        let plural = |minigame::Plural { form, when }| (&*form.leak(), &*when.leak());
        let plurals: &'static [_] = plurals.into_iter().map(plural).collect::<Vec<_>>().leak();
        // Which locales read it, the room answers for each player.
        spoken.push(crate::Language { code, locales: &[], plurals });
        sdk.extend(sdk_lines.map(|file| (code, &*file.leak())));
        game.extend(game_lines.map(|file| (code, &*file.leak())));
    }
    crate::speak(&spoken, sdk)?;
    Ok(game)
}

fn state(game: &Game) -> minigame::State {
    let raw = |players: &[PlayerId]| players.iter().map(|player| player.raw()).collect();
    minigame::State {
        phase: game.phase_name().to_string(),
        ticks: game.ticks(),
        playing: game.playing(),
        lacks: game.lacks(),
        owner: game.owner().map(PlayerId::raw),
        players: raw(game.players()),
        spectators: raw(game.spectators()),
        settings: game.start_settings().as_ref().map(convert::kept_settings),
    }
}
