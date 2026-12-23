//! [`Outside`]: the [`Host`] of a game built as a component. Every method is
//! the call of its name in `wit/game.wit`, its values turned into the
//! boundary's (`convert.rs`), and nothing is decided here.

use std::collections::BTreeSet;

use kermis_lang::{Lang, PerLang};

use super::bindings::kermis::game::room;
use super::convert as to;
use crate::time::Ticks;
use crate::*;

/// The room, on the other side.
#[derive(Default)]
pub(super) struct Outside {
    names: std::cell::RefCell<BTreeSet<&'static str>>,
}

impl Outside {
    /// A block by the name the room gave: a [`Block`]'s name is static, so
    /// each is kept once, for as long as the component.
    pub(super) fn block_named(&self, name: String) -> Block {
        let mut names = self.names.borrow_mut();
        if let Some(known) = names.get(name.as_str()) {
            return Block(known);
        }
        let name = &*name.leak();
        names.insert(name);
        Block(name)
    }

    /// A list of blocks by their names, likewise, for an [`Item::can_break`].
    pub(super) fn blocks_named(&self, names: Vec<String>) -> &'static [Block] {
        // An item that breaks nothing costs nothing, and one that does comes
        // with a player's click: a game that hands such items out leaks a few
        // bytes a click.
        names.into_iter().map(|name| self.block_named(name)).collect::<Vec<_>>().leak()
    }
}

impl Host for Outside {
    fn name(&self, player: PlayerId) -> String {
        room::name(player.raw())
    }

    fn lang(&self, player: PlayerId) -> Lang {
        to::lang(room::reads(player.raw()))
    }

    fn position(&self, player: PlayerId) -> Option<Pos> {
        room::position(player.raw()).map(|at| Pos::new(at.x, at.y, at.z))
    }

    fn teleport(&mut self, player: PlayerId, at: Pos, look: Option<(f32, f32)>) {
        room::teleport(player.raw(), to::pos(at), look.map(to::look));
    }

    fn message(&mut self, audience: Audience, text: &str) {
        room::message(to::audience(audience), text);
    }

    fn answer(&mut self, audience: Audience, answer: &Answer) {
        room::answer_to(to::audience(audience), &to::answer(answer));
    }

    fn title(&mut self, audience: Audience, title: &Title) {
        room::show_title(to::audience(audience), &to::title(title));
    }

    fn actionbar(&mut self, audience: Audience, text: &str) {
        room::actionbar(to::audience(audience), text);
    }

    fn actionbar_hud(&mut self, audience: Audience, line: &HudLine) {
        room::actionbar_hud(to::audience(audience), &to::hud_line(line));
    }

    fn notice(&mut self, audience: Audience, notice: &Notice) {
        room::show_notice(to::audience(audience), &to::notice(notice));
    }

    fn sidebar(&mut self, audience: Audience, sidebar: Option<&PerLang<Sidebar>>) {
        let sidebar = sidebar.map(|sidebar| to::versions(sidebar, to::sidebar));
        room::show_sidebar(to::audience(audience), sidebar.as_deref());
    }

    fn tab_header(&mut self, header: &PerLang<TabHeader>) {
        room::tab_header(&to::versions(header, |header| header.line.clone()));
    }

    fn standing(&mut self, rows: Option<&[TabRow]>) {
        let rows: Option<Vec<_>> = rows.map(|rows| rows.iter().map(to::tab_row).collect());
        room::standing(rows.as_deref());
    }

    fn sound(&mut self, audience: Audience, sound: &Sound) {
        room::play_sound(to::audience(audience), &to::sound(sound));
    }

    fn set_rules(&mut self, rules: &Rules) {
        room::set_rules(&to::rules(rules));
    }

    fn set_spectator(&mut self, player: PlayerId, spectator: bool) {
        room::set_spectator(player.raw(), spectator);
    }

    fn block(&self, at: BlockPos) -> Block {
        self.block_named(room::block(to::block_pos(at)))
    }

    fn fill(&mut self, from: BlockPos, until: BlockPos, block: Block) {
        room::fill(to::block_pos(from), to::block_pos(until), block.name());
    }

    fn load_arena(&mut self, name: &str) {
        room::load_arena(name);
    }

    fn menu(&mut self, player: PlayerId, menu: &PerLang<Menu>) {
        room::show_menu(player.raw(), &to::versions(menu, to::menu));
    }

    fn close_menu(&mut self, player: PlayerId) {
        room::close_menu(player.raw());
    }

    fn screen(&mut self, player: PlayerId, screen: &PerLang<Screen>) {
        room::show_screen(player.raw(), &to::versions(screen, to::screen));
    }

    fn close_screen(&mut self, player: PlayerId) {
        room::close_screen(player.raw());
    }

    fn form(&mut self, player: PlayerId, form: &PerLang<Form>) {
        room::show_form(player.raw(), &to::versions(form, to::form));
    }

    fn close_form(&mut self, player: PlayerId) {
        room::close_form(player.raw());
    }

    fn switch_game(&mut self, player: PlayerId, game: &str) {
        room::switch_game(player.raw(), game);
    }

    fn entry(&mut self, player: PlayerId, option: &str) {
        room::set_entry(player.raw(), option);
    }

    fn own_mode(&mut self, player: PlayerId, ask: OwnModeAsk) {
        room::own_mode(player.raw(), &to::own_mode_ask(ask));
    }

    fn post_effects(&mut self, player: PlayerId, effects: &[String]) {
        room::post_effects(player.raw(), effects);
    }

    fn send_home(&mut self, player: PlayerId, reason: &str) {
        room::send_home(player.raw(), reason);
    }

    fn give(&mut self, player: PlayerId, item: &Item) {
        room::give(player.raw(), &to::item(item));
    }

    fn set_slot(&mut self, player: PlayerId, slot: u8, item: Option<&Item>) {
        room::set_slot(player.raw(), slot, item.map(to::item).as_ref());
    }

    fn bossbar(&mut self, id: &str, bar: Option<&PerLang<Bossbar>>) {
        let bar = bar.map(|bar| to::versions(bar, to::bossbar));
        room::show_bossbar(id, bar.as_deref());
    }

    fn remove_bossbars(&mut self) {
        room::remove_bossbars();
    }

    fn particles(&mut self, at: Pos, particle: Particle, count: u32) {
        room::particles(to::pos(at), to::particle_out(particle), count);
    }

    fn set_team(&mut self, player: PlayerId, team: Option<&TeamLook>) {
        room::set_team(player.raw(), team.map(to::team_look).as_ref());
    }

    fn set_suffix(&mut self, player: PlayerId, suffix: Option<&PerLang<String>>) {
        room::set_suffix(player.raw(), suffix.map(to::words).as_deref());
    }

    fn would_hurt(&self, hit: &Hit) -> Option<f32> {
        room::would_hurt(to::hit(hit))
    }

    fn hurt(&mut self, hit: &Hit, amount: f32) -> Hurt {
        to::hurt(room::hurt_player(to::hit(hit), amount))
    }

    fn set_health(&mut self, player: PlayerId, health: f32) {
        room::set_health(player.raw(), health);
    }

    fn heal(&mut self, player: PlayerId) {
        room::heal(player.raw());
    }

    fn respawn(&mut self, player: PlayerId) {
        room::respawn_player(player.raw());
    }

    fn warn(&mut self, text: &str) {
        room::warn(text);
    }

    fn log(&mut self, text: &str) {
        room::log(text);
    }

    fn mannequin(&mut self, id: &str, mannequin: Option<&Mannequin>) {
        room::stand_mannequin(id, mannequin.map(to::mannequin).as_ref());
    }

    fn remove_mannequins(&mut self) {
        room::remove_mannequins();
    }

    fn camera(&mut self, player: PlayerId, camera: Option<&Camera>) {
        room::set_camera(player.raw(), camera.map(to::camera).as_ref());
    }

    fn intro(&mut self, step: &IntroStep) {
        match step {
            IntroStep::Show(screen) => room::intro(Some(&to::intro_screen(screen))),
            IntroStep::End => room::intro(None),
        }
    }

    fn countdown(&mut self, number: u32, style: CountdownStyle, beat: Ticks) {
        room::countdown(number, to::countdown_style_out(style), beat.0);
    }

    fn scenery(&mut self, scenery: Option<&Scenery>) {
        room::set_scenery(scenery.map(to::scenery).as_ref());
    }

    fn prepare_scenery(&mut self, scenery: Option<&Scenery>) {
        room::prepare_scenery(scenery.map(to::scenery).as_ref());
    }
}
