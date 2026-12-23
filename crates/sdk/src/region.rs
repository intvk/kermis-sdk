//! Region watches (plan §5.6 `watch_region`, §5.4 `EnterRegion` /
//! `LeaveRegion`), computed on the game's side of the [`Host`] boundary.
//!
//! Every tick that has a watch, the SDK asks the host where each playing
//! player is — one [`Host::position`] per player, however many regions are
//! watched — and compares with who was inside each region last tick. That is
//! a few dozen calls a tick for a full room, cheap across a native call and
//! across a WIT import alike, and it keeps the host free of any notion of a
//! region: positions cross already, and the boxes, the ids and who is in
//! which stay with the phase that watches them. A phase that watches nothing
//! costs no call at all.
//!
//! A player is in a region when their feet are: the position the host
//! reports. Spectators are in no region, so a player made a spectator
//! inside one leaves it at the next check, and enters again as a player.

use crate::PlayerId;
use crate::host::{Host, Region};

/// Regions one phase may watch at once (plan §5.8). Checking costs the
/// game's own tick time — each watch is compared against every player every
/// tick — which is why the limit sits here with them; past it
/// [`crate::Room::watch_region`] warns and watches nothing.
pub const MAX_WATCHES: usize = 32;

/// A player crossing a watched region's edge.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Crossing {
    pub player: PlayerId,
    /// The watch's id.
    pub id: String,
    /// In (true) or out.
    pub entered: bool,
}

struct Watch {
    id: String,
    region: Region,
    /// Who was inside at the last check, in the order they came in.
    inside: Vec<PlayerId>,
}

/// The current phase's watches.
#[derive(Default)]
pub(crate) struct Watches {
    watches: Vec<Watch>,
}

impl Watches {
    /// Watch `region` as `id`. A watch of the same id gets the new region
    /// and keeps who was inside, so the next check reports only who crossed
    /// the new edge. False when the limit is reached and nothing was set.
    pub fn watch(&mut self, id: String, region: Region) -> bool {
        if let Some(watch) = self.watches.iter_mut().find(|watch| watch.id == id) {
            watch.region = region;
            return true;
        }
        if self.watches.len() >= MAX_WATCHES {
            return false;
        }
        self.watches.push(Watch { id, region, inside: Vec::new() });
        true
    }

    pub fn unwatch(&mut self, id: &str) {
        self.watches.retain(|watch| watch.id != id);
    }

    /// Drop every watch: the phase they belonged to is over. Nobody is told
    /// they left.
    pub fn clear(&mut self) {
        self.watches.clear();
    }

    /// A player has left the room: they leave every region without a
    /// crossing, the [`crate::Event::Leave`] says it all.
    pub fn forget(&mut self, player: PlayerId) {
        for watch in &mut self.watches {
            watch.inside.retain(|&p| p != player);
        }
    }

    /// Who crossed an edge since the last check: every leave first, then
    /// every enter, each in watch order and then in the order of `players`,
    /// so a player who stepped from one region into another leaves the first
    /// before entering the second.
    pub fn check(&mut self, host: &dyn Host, players: &[PlayerId], spectators: &[PlayerId]) -> Vec<Crossing> {
        if self.watches.is_empty() {
            return Vec::new();
        }
        let positions: Vec<_> = players
            .iter()
            .filter(|player| !spectators.contains(player))
            .filter_map(|&player| Some((player, host.position(player)?)))
            .collect();
        let (mut left, mut entered) = (Vec::new(), Vec::new());
        for watch in &mut self.watches {
            let now: Vec<PlayerId> =
                positions.iter().filter(|(_, pos)| watch.region.contains(*pos)).map(|&(player, _)| player).collect();
            for &player in watch.inside.iter().filter(|player| !now.contains(player)) {
                left.push(Crossing { player, id: watch.id.clone(), entered: false });
            }
            for &player in now.iter().filter(|player| !watch.inside.contains(player)) {
                entered.push(Crossing { player, id: watch.id.clone(), entered: true });
            }
            // Those who stayed, in the order they came, then the newcomers.
            let mut inside: Vec<PlayerId> =
                watch.inside.iter().copied().filter(|player| now.contains(player)).collect();
            inside.extend(now.iter().filter(|player| !watch.inside.contains(player)));
            watch.inside = inside;
        }
        left.append(&mut entered);
        left
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use crate::testing::TestRoom;
    use crate::{Event, GameSetup, Lobby, Next, NoTimer, Phase, Pos, Region, Room, Ticks};

    /// Watches a pad on entry, writes down every crossing; chat `"next"`
    /// moves on to a phase that watches nothing, `"more"` tries to watch
    /// one region too many, `"off"` stops watching the pad.
    struct Pads {
        heard: Heard,
    }

    const PAD: Region = Region { min: Pos::new(2.0, 64.0, 2.0), max: Pos::new(4.0, 66.0, 4.0) };

    impl Phase for Pads {
        type Timer = NoTimer;

        fn enter(&mut self, room: &mut Room) {
            room.watch_region("pad", PAD);
        }

        fn handle(&mut self, room: &mut Room, event: Event<NoTimer>) -> Next {
            let line = match &event {
                Event::EnterRegion(player, id) => format!("{} in {id}", room.name(*player)),
                Event::LeaveRegion(player, id) => format!("{} out of {id}", room.name(*player)),
                Event::Chat(chat) if chat.text == "next" => {
                    return Next::to(Pads { heard: Rc::new(RefCell::new(Vec::new())) });
                }
                Event::Chat(chat) if chat.text == "more" => {
                    for n in 0..super::MAX_WATCHES {
                        room.watch_region(format!("extra{n}"), PAD);
                    }
                    return Next::Stay;
                }
                Event::Chat(chat) if chat.text == "off" => {
                    room.unwatch_region("pad");
                    return Next::Stay;
                }
                Event::Chat(chat) if chat.text == "watch" => {
                    room.make_spectator(chat.player);
                    return Next::Stay;
                }
                _ => return Next::Stay,
            };
            // Cancelling a crossing is refused like any uncancellable event.
            room.cancel();
            self.heard.borrow_mut().push((room.tick(), line));
            Next::Stay
        }
    }

    /// What the phase announced, with the tick of each line.
    type Heard = Rc<RefCell<Vec<(u64, String)>>>;

    fn pads() -> (TestRoom, Heard) {
        let heard = Rc::new(RefCell::new(Vec::new()));
        let log = Rc::clone(&heard);
        let room = TestRoom::new(move |g: &mut GameSetup| {
            g.lobby(Lobby { min_players: 1, max_players: 8, countdown: Ticks(0) });
            g.on_start(move |_| Next::to(Pads { heard: Rc::clone(&log) }));
        });
        (room, heard)
    }

    fn lines(heard: &Heard) -> Vec<String> {
        heard.borrow().iter().map(|(_, line)| line.clone()).collect()
    }

    #[test]
    fn a_crossing_is_reported_once_each_way() {
        let (mut t, heard) = pads();
        let alice = t.join("Alice");
        let bob = t.join("Bob");
        t.run_until_phase("Pads", 5).expect("started");
        t.move_player(alice, Pos::new(3.0, 64.0, 3.0));
        t.run_ticks(3);
        t.move_player(alice, Pos::new(3.5, 65.0, 3.5));
        t.move_player(bob, Pos::new(4.0, 66.0, 4.0));
        t.run_ticks(2);
        t.move_player(alice, Pos::new(0.5, 65.0, 0.5));
        t.run_ticks(2);
        assert_eq!(lines(&heard), ["Alice in pad", "Bob in pad", "Alice out of pad"]);
        assert_eq!(t.warnings(), ["cancel: this event cannot be cancelled"; 3]);
    }

    #[test]
    fn spectators_are_in_no_region_and_leavers_cross_nothing() {
        let (mut t, heard) = pads();
        let alice = t.join("Alice");
        let bob = t.join("Bob");
        t.run_until_phase("Pads", 5).expect("started");
        t.move_player(alice, Pos::new(3.0, 65.0, 3.0));
        t.move_player(bob, Pos::new(3.0, 65.0, 3.0));
        t.run_ticks(1);
        t.chat(alice, "watch");
        t.leave(bob);
        t.run_ticks(2);
        assert_eq!(lines(&heard), ["Alice in pad", "Bob in pad", "Alice out of pad"]);
    }

    #[test]
    fn watches_belong_to_the_phase_and_are_limited() {
        let (mut t, heard) = pads();
        let alice = t.join("Alice");
        t.run_until_phase("Pads", 5).expect("started");
        t.move_player(alice, Pos::new(3.0, 65.0, 3.0));
        t.run_ticks(1);
        // One watch already: thirty-one more fit, the thirty-second does not.
        t.chat(alice, "more");
        t.run_ticks(1);
        assert_eq!(t.warnings().iter().filter(|w| w.contains("regions")).count(), 1, "{:?}", t.warnings());
        // The old phase's watches go with it, and nobody is told they left:
        // its log (the new phase keeps one of its own) hears nothing more.
        let before = heard.borrow().len();
        t.chat(alice, "next");
        t.run_ticks(2);
        assert_eq!(heard.borrow().len(), before, "the old phase hears nothing more");

        let (mut t, heard) = pads();
        let alice = t.join("Alice");
        t.run_until_phase("Pads", 5).expect("started");
        t.move_player(alice, Pos::new(3.0, 65.0, 3.0));
        t.run_ticks(1);
        t.chat(alice, "off");
        t.move_player(alice, Pos::new(0.5, 65.0, 0.5));
        t.run_ticks(2);
        assert_eq!(lines(&heard), ["Alice in pad"], "unwatched: no leave");
    }

    #[test]
    fn regions_contain_their_corners_and_the_nearest_point_is_inside() {
        let region = Region::new(Pos::new(4.0, 70.0, 4.0), Pos::new(-4.0, 60.0, -4.0));
        assert_eq!(region.min, Pos::new(-4.0, 60.0, -4.0));
        assert!(region.contains(Pos::new(4.0, 60.0, -4.0)));
        assert!(!region.contains(Pos::new(4.01, 65.0, 0.0)));
        assert!(!region.contains(Pos::new(f64::NAN, 65.0, 0.0)));
        let broken = Region::new(Pos::new(f64::NAN, 64.0, 0.0), Pos::new(1.0, 66.0, 1.0));
        assert!(broken.min.x.is_nan() && broken.max.x.is_nan(), "kept, not swapped for the other corner");
        assert!(!broken.contains(Pos::new(0.5, 65.0, 0.5)));
        assert_eq!(region.nearest(Pos::new(10.0, 50.0, 1.0)), Pos::new(4.0, 60.0, 1.0));
        // Corners in any order, as a phase may write them.
        let flipped = Region { min: Pos::new(4.0, 70.0, 4.0), max: Pos::new(-4.0, 60.0, -4.0) };
        assert!(flipped.contains(Pos::new(0.0, 65.0, 0.0)));
        assert_eq!(flipped.nearest(Pos::new(10.0, 50.0, 1.0)), Pos::new(4.0, 60.0, 1.0));
        let blocks = Region::blocks(crate::BlockPos::new(1, 64, 1), crate::BlockPos::new(0, 64, 0));
        assert_eq!((blocks.min, blocks.max), (Pos::new(0.0, 64.0, 0.0), Pos::new(2.0, 65.0, 2.0)));
    }
}
