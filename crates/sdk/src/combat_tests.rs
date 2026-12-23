//! Combat on the in-memory host: a hit carried from Attack through Damage
//! to Death in one tick, a phase's cancel and its own damage, friendly
//! fire, `set_health`, and where the dead come back.

use std::cell::RefCell;
use std::rc::Rc;

use crate::testing::{Call, SPAWN, TestRoom};
use crate::{
    Color, DamageCause, DamageEvent, DeathEvent, Ending, Event, GameSetup, Hit, Lobby, MAX_HEALTH, Next, NoTimer,
    Phase, PlayerId, Respawn, Room, RoomEvent, Rules, Ticks,
};

/// What the phase heard, with the tick each came in.
type Heard = Rc<RefCell<Vec<(u64, Event<NoTimer>)>>>;

/// How the phase answers a hit.
#[derive(Clone, Copy, Default)]
struct Answer {
    cancel_attack: bool,
    attack_damage: Option<f32>,
    cancel_damage: bool,
    damage: Option<f32>,
}

/// A fight with pvp and damage on, and chat lines for the actions: `team`
/// puts players 1 and 2 on one team, `kill <n>`, `hp <n> <value>`,
/// `heal <n>`, `spectate <n>`, `end`.
struct Fight {
    heard: Heard,
    answer: Answer,
    rules: Rules,
}

fn player(text: &str) -> PlayerId {
    PlayerId::from_raw(text.parse().expect("a player number"))
}

impl Phase for Fight {
    type Timer = NoTimer;

    fn rules(&self) -> Rules {
        self.rules.clone()
    }

    fn handle(&mut self, room: &mut Room, event: Event<NoTimer>) -> Next {
        self.heard.borrow_mut().push((room.tick(), event.clone()));
        match event {
            Event::Attack(_) => {
                if self.answer.cancel_attack {
                    room.cancel();
                }
                if let Some(damage) = self.answer.attack_damage {
                    room.set_damage(damage);
                }
            }
            Event::Damage(_) => {
                if self.answer.cancel_damage {
                    room.cancel();
                }
                if let Some(damage) = self.answer.damage {
                    room.set_damage(damage);
                }
            }
            Event::Chat(chat) => {
                let words: Vec<&str> = chat.text.split(' ').collect();
                match words.as_slice() {
                    ["team"] => {
                        room.team_create("red", "Red", Color::Red);
                        room.team_join(player("1"), "red");
                        room.team_join(player("2"), "red");
                    }
                    ["kill", who] => room.set_health(player(who), 0.0),
                    ["hp", who, value] => room.set_health(player(who), value.parse().expect("a health")),
                    ["heal", who] => room.heal(player(who)),
                    ["spectate", who] => room.make_spectator(player(who)),
                    ["end"] => return Next::end(Ending::none("over").lasting(Ticks(2))),
                    _ => {}
                }
            }
            _ => {}
        }
        Next::Stay
    }
}

fn fight_rules() -> Rules {
    Rules { pvp: true, damage: true, ..Rules::default() }
}

/// A room in the fight with Alice (1) and Bob (2), and what its phase hears.
fn fight(answer: Answer, rules: Rules) -> (TestRoom, Heard, PlayerId, PlayerId) {
    let heard = Heard::default();
    let phase_heard = heard.clone();
    let mut t = TestRoom::new(move |g: &mut GameSetup| {
        g.lobby(Lobby { min_players: 2, max_players: 8, countdown: Ticks(0) });
        g.on_start(move |_| Next::to(Fight { heard: phase_heard.clone(), answer, rules: rules.clone() }));
    });
    let alice = t.join("Alice");
    let bob = t.join("Bob");
    t.run_until_phase("Fight", 10).expect("the fight");
    heard.borrow_mut().clear();
    (t, heard, alice, bob)
}

/// The combat events heard, in order, with their ticks.
fn combat(heard: &Heard) -> Vec<(u64, Event<NoTimer>)> {
    heard
        .borrow()
        .iter()
        .filter(|(_, event)| matches!(event, Event::Attack(_) | Event::Damage(_) | Event::Death(_)))
        .cloned()
        .collect()
}

fn hurts(t: &TestRoom) -> Vec<(PlayerId, f32)> {
    t.host
        .calls
        .iter()
        .filter_map(|(_, call)| match call {
            Call::Hurt(hit, amount) => Some((hit.player, *amount)),
            _ => None,
        })
        .collect()
}

fn calls_of(t: &TestRoom, wanted: impl Fn(&Call) -> bool) -> Vec<(u64, Call)> {
    t.host.calls.iter().filter(|(_, call)| wanted(call)).cloned().collect()
}

#[test]
fn a_killing_hit_is_attack_then_damage_then_death_in_one_tick() {
    let (mut t, heard, alice, bob) = fight(Answer::default(), fight_rules());
    t.host.health.insert(bob, 3.0);
    assert!(t.attack(alice, bob, 5.0));
    t.run_ticks(1);
    let now = t.game.ticks() - 1;
    let attack = crate::AttackEvent { attacker: alice, victim: bob, damage: 5.0 };
    assert_eq!(
        combat(&heard),
        [
            (now, Event::Attack(attack)),
            (now, Event::Damage(DamageEvent { player: bob, cause: DamageCause::Attack, amount: 5.0 })),
            (now, Event::Death(DeathEvent { player: bob, killer: Some(alice) })),
        ]
    );
    assert_eq!(hurts(&t), [(bob, 5.0)]);
    // Back at spawn, at full health: the default rule.
    assert_eq!(t.host.health_of(bob), MAX_HEALTH);
    assert_eq!(calls_of(&t, |call| matches!(call, Call::Respawn(_))), [(now, Call::Respawn(bob))]);
    assert!(t.spectators().is_empty());
}

#[test]
fn a_hit_that_does_not_kill_ends_at_damage() {
    let (mut t, heard, alice, bob) = fight(Answer::default(), fight_rules());
    t.attack(alice, bob, 4.0);
    t.run_ticks(1);
    assert_eq!(combat(&heard).len(), 2, "{:?}", combat(&heard));
    assert_eq!(t.host.health_of(bob), MAX_HEALTH - 4.0);
}

#[test]
fn a_cancelled_attack_never_becomes_damage() {
    let answer = Answer { cancel_attack: true, ..Answer::default() };
    let (mut t, heard, alice, bob) = fight(answer, fight_rules());
    t.attack(alice, bob, 4.0);
    t.run_ticks(1);
    let events: Vec<Event<NoTimer>> = combat(&heard).into_iter().map(|(_, event)| event).collect();
    assert!(matches!(events.as_slice(), [Event::Attack(_)]), "{events:?}");
    assert!(hurts(&t).is_empty());
    assert_eq!(t.cancelled.len(), 1, "the host is told the attack was cancelled");
    assert_eq!(t.host.health_of(bob), MAX_HEALTH);
}

#[test]
fn a_cancelled_damage_is_not_taken() {
    let answer = Answer { cancel_damage: true, ..Answer::default() };
    let (mut t, _heard, alice, bob) = fight(answer, fight_rules());
    t.attack(alice, bob, 4.0);
    t.hurt(bob, DamageCause::Fall, 2.0);
    t.run_ticks(1);
    assert!(hurts(&t).is_empty());
    // The fall was a host event, so its cancel goes back too; the attack
    // was not cancelled, its damage was.
    assert_eq!(
        t.cancelled.iter().map(|(_, event)| event.clone()).collect::<Vec<_>>(),
        [RoomEvent::Damage(Hit { player: bob, cause: DamageCause::Fall, amount: 2.0, attacker: None })]
    );
}

#[test]
fn the_damage_a_phase_sets_is_the_damage_taken() {
    // At the attack: the damage before armor, which the Damage then carries.
    let answer = Answer { attack_damage: Some(7.0), ..Answer::default() };
    let (mut t, heard, alice, bob) = fight(answer, fight_rules());
    t.attack(alice, bob, 4.0);
    t.run_ticks(1);
    let amounts: Vec<f32> = combat(&heard)
        .into_iter()
        .filter_map(|(_, event)| match event {
            Event::Damage(damage) => Some(damage.amount),
            _ => None,
        })
        .collect();
    assert_eq!(amounts, [7.0]);
    assert_eq!(hurts(&t), [(bob, 7.0)]);

    // At the damage: the health lost, here enough to kill.
    let answer = Answer { damage: Some(25.0), ..Answer::default() };
    let (mut t, heard, _alice, bob) = fight(answer, fight_rules());
    t.hurt(bob, DamageCause::Fall, 1.0);
    t.run_ticks(1);
    assert_eq!(hurts(&t), [(bob, 25.0)]);
    let deaths = combat(&heard).into_iter().filter(|(_, event)| matches!(event, Event::Death(_))).count();
    assert_eq!(deaths, 1);

    // Nonsense is zero, with a warning.
    let answer = Answer { damage: Some(f32::NAN), ..Answer::default() };
    let (mut t, _heard, _alice, bob) = fight(answer, fight_rules());
    t.hurt(bob, DamageCause::Game, 1.0);
    t.run_ticks(1);
    assert_eq!(hurts(&t), [(bob, 0.0)]);
    assert!(t.warnings().iter().any(|warning| warning.starts_with("set_damage:")), "{:?}", t.warnings());
}

#[test]
fn teammates_hit_each_other_only_with_friendly_fire() {
    let (mut t, heard, alice, bob) = fight(Answer::default(), fight_rules());
    t.chat(alice, "team");
    t.run_ticks(1);
    t.attack(alice, bob, 4.0);
    t.run_ticks(1);
    assert!(combat(&heard).is_empty(), "the phase never hears it");
    assert!(hurts(&t).is_empty());
    assert!(matches!(t.cancelled.as_slice(), [(_, RoomEvent::Attack(_))]), "and it counts as cancelled");

    let (mut t, heard, alice, bob) = fight(Answer::default(), Rules { friendly_fire: true, ..fight_rules() });
    t.chat(alice, "team");
    t.run_ticks(1);
    t.attack(alice, bob, 4.0);
    t.run_ticks(1);
    assert_eq!(combat(&heard).len(), 2);
    assert_eq!(hurts(&t), [(bob, 4.0)]);
}

#[test]
fn set_health_zero_is_a_death_next_tick_with_no_killer() {
    let (mut t, heard, alice, bob) = fight(Answer::default(), fight_rules());
    // Bob was hit by Alice a moment ago; set_health still has no killer.
    t.attack(alice, bob, 1.0);
    t.run_ticks(1);
    t.chat(alice, "kill 2");
    t.run_ticks(1);
    let killed_at = t.game.ticks() - 1;
    assert!(combat(&heard).iter().all(|(_, event)| !matches!(event, Event::Death(_))), "not from inside the call");
    t.run_ticks(1);
    let deaths: Vec<(u64, Event<NoTimer>)> =
        combat(&heard).into_iter().filter(|(_, event)| matches!(event, Event::Death(_))).collect();
    assert_eq!(deaths, [(killed_at + 1, Event::Death(DeathEvent { player: bob, killer: None }))]);
    assert_eq!(t.host.health_of(bob), MAX_HEALTH);
}

#[test]
fn set_health_clamps_and_skips_spectators() {
    let (mut t, _heard, alice, bob) = fight(Answer::default(), fight_rules());
    for line in ["hp 1 30", "hp 1 -3", "hp 1 NaN", "hp 1 inf", "hp 1 12.5"] {
        t.chat(alice, line);
    }
    t.chat(alice, "spectate 2");
    t.chat(alice, "hp 2 5");
    t.chat(alice, "heal 2");
    t.chat(alice, "hp 9 5");
    t.run_ticks(1);
    let set: Vec<Call> = calls_of(&t, |call| matches!(call, Call::SetHealth(..) | Call::Heal(_)))
        .into_iter()
        .map(|(_, call)| call)
        .collect();
    assert_eq!(
        set,
        [
            Call::SetHealth(alice, MAX_HEALTH),
            Call::SetHealth(alice, 0.0),
            Call::SetHealth(alice, MAX_HEALTH),
            Call::SetHealth(alice, 12.5),
        ]
    );
    let warned = t.warnings().into_iter().filter(|warning| warning.starts_with("set_health:")).count();
    assert_eq!(warned, 3, "below zero, not a number, not finite: {:?}", t.warnings());
    assert!(t.spectators().contains(&bob));
}

#[test]
fn the_dead_come_back_as_the_respawn_rule_says() {
    let (mut t, _heard, alice, bob) = fight(Answer::default(), Rules { respawn: Respawn::Spectator, ..fight_rules() });
    t.move_player(bob, crate::Pos::new(3.0, 70.0, 3.0));
    t.attack(alice, bob, 30.0);
    t.run_ticks(1);
    assert_eq!(t.spectators(), [bob]);
    assert!(t.host.spectators.contains(&bob));
    assert_eq!(t.host.players[&bob].1, crate::Pos::new(3.0, 70.0, 3.0), "where they fell");
    assert!(calls_of(&t, |call| matches!(call, Call::Respawn(_))).is_empty());
    // A spectator takes no more hits.
    assert!(!t.attack(alice, bob, 30.0));
    assert!(!t.hurt(bob, DamageCause::Void, 4.0));

    let (mut t, _heard, alice, bob) = fight(Answer::default(), Rules { respawn: Respawn::AtSpawn, ..fight_rules() });
    t.move_player(bob, crate::Pos::new(3.0, 70.0, 3.0));
    t.attack(alice, bob, 30.0);
    t.run_ticks(1);
    assert!(t.spectators().is_empty());
    assert_eq!(t.host.players[&bob].1, SPAWN);
}

#[test]
fn nothing_hurts_while_damage_is_off() {
    let (mut t, heard, alice, bob) = fight(Answer::default(), Rules { pvp: true, damage: false, ..Rules::default() });
    t.attack(alice, bob, 30.0);
    t.run_ticks(1);
    let events: Vec<Event<NoTimer>> = combat(&heard).into_iter().map(|(_, event)| event).collect();
    assert!(matches!(events.as_slice(), [Event::Attack(_)]), "the swing is heard, no damage: {events:?}");
    assert!(hurts(&t).is_empty());
    assert!(!t.hurt(bob, DamageCause::Fall, 3.0), "the host reports no damage either");
}

#[test]
fn the_ending_and_the_lobby_leave_everybody_whole() {
    let (mut t, _heard, alice, bob) = fight(Answer::default(), fight_rules());
    t.attack(alice, bob, 6.0);
    t.run_ticks(1);
    t.chat(alice, "end");
    t.run_ticks(1);
    assert_eq!(t.phase(), "Ending");
    let healed = calls_of(&t, |call| matches!(call, Call::Heal(_))).len();
    assert_eq!(healed, 2, "the Ending heals both");
    assert_eq!(t.host.health_of(bob), MAX_HEALTH);
    // The lobby lets two straight through into a new fight.
    t.run_until_phase("Fight", 10).expect("back through the lobby");
    let healed = calls_of(&t, |call| matches!(call, Call::Heal(_))).len();
    assert_eq!(healed, 4, "and so does the lobby");
}
