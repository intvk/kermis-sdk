//! A block of the floor turns to gold; whoever stands on it first has a
//! point, and the next one turns. The first to have enough points wins.

use std::collections::BTreeMap;

use kermis_sdk::prelude::*;

/// The floor's layer: players stand one above it.
const FLOOR_Y: i32 = 64;
const TOP: f64 = FLOOR_Y as f64 + 1.0;
/// The floor reaches this far from the middle, in blocks.
const REACH: i32 = 8;
/// How far from the middle players start.
const RING: f64 = 5.0;
/// The points that win.
pub const POINTS: u32 = 5;
const FLOOR: Block = Block("minecraft:white_concrete");
pub const GOLD: Block = Block("minecraft:gold_block");
const MIDDLE: Pos = Pos::new(0.5, TOP, 0.5);
/// Whoever is below this has fallen off.
const VOID_BELOW: f64 = 55.0;

kermis_sdk::game!(open);

/// What the room calls once, to learn what the game is.
pub fn open(g: &mut GameSetup) {
    // The numbers of players are in game.toml too.
    g.lobby(Lobby { min_players: 2, max_players: 8, countdown: Secs(5) });
    g.late_join(LateJoin::Spectate);
    // The same as `name` in game.toml.
    g.id("gold_rush");
    g.strings(lang_files!());
    g.start_command(Perm::Owner);
    g.on_start(|_room| {
        let script = Script::new().run(prepare).freeze_players().countdown(3).sound(Sound::PLING).unfreeze_players();
        Next::to(script.then(|_room| Next::to(Race::default())))
    });
}

/// A fresh floor, and everybody in a ring on it, facing the middle.
fn prepare(room: &mut Room) {
    room.fill(BlockPos::new(-REACH, FLOOR_Y, -REACH), BlockPos::new(REACH, FLOOR_Y, REACH), FLOOR);
    let players = room.players();
    for (index, &player) in players.iter().enumerate() {
        let angle = std::f64::consts::TAU * index as f64 / players.len() as f64;
        let at = Pos::new(MIDDLE.x + RING * angle.cos(), TOP, MIDDLE.z + RING * angle.sin());
        room.teleport_facing(player, at, look_at(at, MIDDLE).0, 0.0);
    }
    room.broadcast(tr!("kermis.game.gold_rush.rules.gold"));
    room.broadcast(tr!("kermis.game.gold_rush.rules.win", points = POINTS));
}

/// The game itself, from the go to a winner.
#[derive(Default)]
struct Race {
    points: BTreeMap<PlayerId, u32>,
    gold: Option<BlockPos>,
}

/// What this phase has timers for.
#[derive(Clone, Copy)]
enum Timer {
    /// Look who stands where.
    Look,
}

impl Race {
    /// Another block turns to gold.
    fn turn(&mut self, room: &mut Room) {
        if let Some(old) = self.gold.take() {
            room.set_block(old, FLOOR);
        }
        // Not under anybody's feet: that would be luck.
        let mut free: Vec<BlockPos> = (-REACH..=REACH)
            .flat_map(|x| (-REACH..=REACH).map(move |z| BlockPos::new(x, FLOOR_Y, z)))
            .collect();
        for player in room.players() {
            if let Some(at) = room.position(player) {
                free.retain(|block| (f64::from(block.x) - at.x).hypot(f64::from(block.z) - at.z) > 3.0);
            }
        }
        room.shuffle(&mut free);
        if let Some(&next) = free.first() {
            room.set_block(next, GOLD);
            self.gold = Some(next);
        }
    }

    /// The list on Tab, the most points first.
    fn show(&self, room: &mut Room) {
        let mut players = room.players();
        players.sort_by_key(|player| std::cmp::Reverse(self.points.get(player)));
        let standing = players.into_iter().fold(Standing::new(), |standing, player| {
            standing.player(player, self.points.get(&player).copied().unwrap_or(0) as i32, false)
        });
        room.standing(&standing);
    }

    /// Whoever stands on the gold.
    fn first(&self, room: &Room) -> Option<PlayerId> {
        let gold = self.gold?;
        let on_it = |player: &PlayerId| {
            room.position(*player).is_some_and(|at| at.y < TOP + 0.1 && BlockPos::containing(at).up(-1) == gold)
        };
        room.players().into_iter().find(on_it)
    }
}

impl Phase for Race {
    type Timer = Timer;

    fn rules(&self) -> Rules {
        Rules { void_below: Some(VOID_BELOW), ..Rules::default() }
    }

    fn enter(&mut self, room: &mut Room) {
        room.every(Ticks(1), Timer::Look);
        self.turn(room);
        self.show(room);
    }

    fn handle(&mut self, room: &mut Room, event: Event<Timer>) -> Next {
        match event {
            Event::Timer(Timer::Look) => {
                let Some(player) = self.first(room) else { return Next::Stay };
                let points = self.points.entry(player).or_default();
                *points += 1;
                let won = *points >= POINTS;
                room.event(
                    tr!("kermis.game.gold_rush.scored", player = room.name(player)),
                    [(player, tr!("kermis.game.gold_rush.you_scored"))],
                );
                room.sound_all(&Sound::PLING);
                self.show(room);
                if won {
                    return Next::end(Ending::winner(Some(player)).catch_falls(MIDDLE).rematch());
                }
                self.turn(room);
            }
            Event::FellIntoVoid(player) => room.teleport(player, MIDDLE),
            // Alone there is nobody to race.
            Event::Leave(_) => {
                if let &[last] = room.players().as_slice() {
                    return Next::end(Ending::winner(Some(last)).catch_falls(MIDDLE).rematch());
                }
            }
            _ => {}
        }
        Next::Stay
    }
}
