//! The room menu's Players page and the team pages: who may be moved, a press
//! on them, and how they are drawn (`settings_menu.rs`, "Players").

use super::sheet::{Sheet, SheetButton};
use super::*;

/// A name to pick on the Players page: `pick.<player>`, the player's raw id.
const PICK_BUTTON: &str = "pick.";
/// Move here, or a team to move to: `move.<slot>`.
const MOVE_BUTTON: &str = "move.";
/// A card's heading on the overview, opening its team's page:
/// `team.<slot>`.
const TEAM_BUTTON: &str = "team.";
/// A team page's pager.
const MEMBERS_PREV: &str = "members.prev";
const MEMBERS_NEXT: &str = "members.next";

/// The most teams the Players page shows as columns side by side: four
/// columns of a 16-character name are as wide as a drawn screen holds
/// (`room/form_draw.rs` in the room: `BOARD_COLUMN`, `MAX_SCREEN_WIDTH`).
/// More are the overview. Recompute with those widths.
const COLUMNS_MAX_TEAMS: usize = 4;

/// The most names a column of the Players page holds: a team past it makes
/// the page the overview. A drawn screen has 24 rows (the room's
/// `MAX_SCREEN_ROWS`): the first left free, six of body (who picks, who
/// watches, that a move waits for the next game, the pick's hint, a
/// press's answer and the gap under it), a free row and the headings, a
/// row a name, a free row and the moves: 11 and this. And four columns of
/// it are 4 + 4 × 13 + 3 tiles and buttons and five lines of text, the 64
/// elements a screen has (`MAX_SCREEN_ELEMENTS`), and 60 of the 64 buttons a
/// form has (`MAX_FORM_BUTTONS`). The room's tests draw a page at it whole
/// and one a name longer not (`form_draw_tests.rs`). Recompute from those
/// limits and the page's lines.
pub const MAX_COLUMN_MEMBERS: usize = 13;

/// Cards a row of the overview has: as many as columns the Players page
/// has at most, so a card is a column's width.
const CARDS_A_ROW: usize = COLUMNS_MAX_TEAMS;
/// Names a card of the overview shows; the rest it counts.
const CARD_MEMBERS: usize = 4;
/// Names a row of a team page has: a card row's width.
const TEAM_PAGE_COLUMNS: usize = CARDS_A_ROW;
/// Names a team page shows at once, six rows of four; past them it pages.
/// The page's rows: the first free, six of body, a free row, six of names,
/// two rows of teams to move to (seven at four a row) with a free row above
/// each, a free row and the pager: 20 of a drawn screen's 24, the four
/// left for a body that wraps (a long list of who watches).
const TEAM_PAGE_MEMBERS: usize = 6 * TEAM_PAGE_COLUMNS;

/// Whom `viewer` moves with Players' move buttons, if anybody: the player
/// they picked, when the rule lets them move somebody else; else
/// themself, when it lets them. `None` for nobody.
fn mover_target(state: &State, viewer: PlayerId, picked: Option<PlayerId>) -> Option<PlayerId> {
    if picks_others(state, viewer) {
        picked.filter(|&picked| may_pick(state, viewer, picked))
    } else {
        team_layout::may_move(state, viewer, viewer).is_ok().then_some(viewer)
    }
}

/// Whether the rule lets `viewer` move somebody other than themself: then
/// the Players page offers the names to pick.
fn picks_others(state: &State, viewer: PlayerId) -> bool {
    state.players.iter().any(|&player| player != viewer && team_layout::may_move(state, viewer, player).is_ok())
}

/// Whether `viewer` may pick `player` on the Players page: a member of a
/// team the rule lets them move, while they pick at all.
pub(super) fn may_pick(state: &State, viewer: PlayerId, player: PlayerId) -> bool {
    picks_others(state, viewer)
        && team_layout::may_move(state, viewer, player).is_ok()
        && team_layout::lineup(state).iter().any(|(_, members)| members.contains(&player))
}

/// Whether the Players page is the overview rather than columns: more
/// teams than columns fit, or a team longer than a column holds.
fn shows_overview(lineup: &[(u8, Vec<PlayerId>)]) -> bool {
    lineup.len() > COLUMNS_MAX_TEAMS || lineup.iter().any(|(_, members)| members.len() > MAX_COLUMN_MEMBERS)
}

/// A team's members, if the team is there.
pub(super) fn members_of(lineup: &[(u8, Vec<PlayerId>)], slot: u8) -> Option<&[PlayerId]> {
    lineup.iter().find(|(known, _)| *known == slot).map(|(_, members)| members.as_slice())
}

/// How many pages of names a team page has: at least one.
pub(super) fn team_pages(members: &[PlayerId]) -> usize {
    members.len().div_ceil(TEAM_PAGE_MEMBERS).max(1)
}

/// Whether `page`, as `viewer` sees it, shows `player` as a name to pick:
/// one the rule lets them pick, on the columns or on their team's page.
fn shows_pick(state: &State, lineup: &[(u8, Vec<PlayerId>)], page: Page, viewer: PlayerId, player: PlayerId) -> bool {
    let shown = match page {
        Page::Players => !shows_overview(lineup),
        Page::Team(slot) => members_of(lineup, slot).is_some_and(|members| members.contains(&player)),
        _ => false,
    };
    shown && may_pick(state, viewer, player)
}

/// A press on the Players page or a team page (the page the player has
/// open): a name picked or unpicked, a move, a team opened, a team page
/// turned, or back.
pub(super) fn players_answer(state: &mut State, host: &mut dyn Host, answer: &FormAnswer, lobby: bool) {
    let viewer = answer.player;
    let FormAction::Button(button) = &answer.action else {
        // An edit: the page has no inputs.
        show(state, host, viewer);
        return;
    };
    let Some(&mut Open { page, picked, team_page, .. }) = state.room_menus.get_mut(viewer) else { return };
    let lineup = team_layout::lineup(state);
    let overview = shows_overview(&lineup);
    let mut moved = false;
    let mut notice = Vec::new();
    let (mut to, mut pick, mut at) = (page, picked, team_page);
    let slot_of = |rest: Option<&str>| rest.and_then(|slot| slot.parse::<u8>().ok());
    if button == BACK {
        // A team page goes back to the overview, the pick kept; the Players
        // page to Room, the pick gone.
        if page == Page::Players {
            pick = None;
        }
        to = if page == Page::Players { Page::Room } else { Page::Players };
    } else if let Some(raw) = button.strip_prefix(PICK_BUTTON) {
        let player = raw.parse().ok().map(PlayerId::from_raw);
        // Only a name the page shows to pick: one the rule lets the viewer
        // move.
        if let Some(player) = player.filter(|&player| shows_pick(state, &lineup, page, viewer, player)) {
            pick = if picked == Some(player) { None } else { Some(player) };
        }
    } else if let Some(slot) = slot_of(button.strip_prefix(TEAM_BUTTON)) {
        // Only a card the overview shows.
        if page == Page::Players && overview && members_of(&lineup, slot).is_some() {
            (to, at) = (Page::Team(slot), 0);
        }
    } else if let Some(slot) = slot_of(button.strip_prefix(MOVE_BUTTON)) {
        // Only where the page shows moves: the columns or a team page. Nobody
        // to move without a pick, for a viewer who picks; the door refuses
        // everything else.
        if page != Page::Players || !overview {
            let target = mover_target(state, viewer, picked).unwrap_or(viewer);
            match team_layout::move_to(state, host, viewer, target, slot, lobby) {
                // The one moved hears of it there.
                Ok(done) => {
                    moved = true;
                    notice.push((Tone::Success, done));
                    pick = None;
                }
                Err(why) => notice.push((Tone::Failure, why)),
            }
        }
    } else if let Page::Team(slot) = page
        && let Some(members) = members_of(&lineup, slot)
    {
        let pages = team_pages(members);
        match button.as_str() {
            MEMBERS_PREV => at = (team_page + pages - 1) % pages,
            MEMBERS_NEXT => at = (team_page + 1) % pages,
            _ => {}
        }
    }
    let Some(open) = state.room_menus.get_mut(viewer) else { return };
    (open.page, open.picked, open.team_page) = (to, pick, at);
    let result = notice.last().map(|&(tone, _)| tone);
    open.notice.extend(notice);
    answer_sound(host, viewer, result);
    if moved {
        // Every open Players and team page, the viewer's among them.
        redraw_players(state, host);
    } else {
        show(state, host, viewer);
    }
}

/// Names as one text: "A, B, C", or "nobody".
fn names(host: &dyn Host, players: &[PlayerId]) -> Text {
    if players.is_empty() {
        return tr!("kermis.global.team.nobody");
    }
    Text::plain(players.iter().map(|&player| host.name(player)).collect::<Vec<_>>().join(", "))
}

/// The Players page, or a team page, as `viewer` sees it, `picked` their
/// pick (one they may pick), `team_page` the team page's page of names (one
/// it has): see the module docs. Everything it offers is what
/// [`team_layout::may_move`] allows; [`team_layout::lineup`] says who is
/// where.
pub(super) fn players_page(
    state: &State,
    host: &dyn Host,
    viewer: PlayerId,
    page: Page,
    picked: Option<PlayerId>,
    team_page: usize,
) -> Sheet {
    let live = state.settings.as_ref().expect("a Players page is a team game's, which has settings");
    let mut sheet = Sheet::new(tr!("kermis.global.menu.players_title", game = live.label("title")));
    sheet.back = true;
    let watching: Vec<PlayerId> = state.players.iter().copied().filter(|p| state.spectators.contains(p)).collect();
    let lineup = team_layout::lineup(state);
    let Some((TeamMode::Teams(_), pick)) = team_layout::planned(state) else {
        // A free-for-all: who plays, who watches.
        sheet.line(tr!("kermis.global.team.off"));
        let playing: Vec<PlayerId> = state.players.iter().copied().filter(|p| !watching.contains(p)).collect();
        sheet.line(tr!("kermis.global.menu.players_playing", players = names(host, &playing)));
        if !watching.is_empty() {
            sheet.line_as(Tone::Muted, tr!("kermis.global.menu.players_watching", players = names(host, &watching)));
        }
        return sheet;
    };
    let pick = Text::derived(crate::staging::sdk_key(&format!("choice.{}.{}", team_layout::TEAM_PICK, pick.id())));
    sheet.line_as(Tone::Muted, tr!("kermis.global.team.header", pick = pick));
    if !watching.is_empty() {
        sheet.line_as(Tone::Muted, tr!("kermis.global.menu.players_watching", players = names(host, &watching)));
    }
    if state.room_menus.in_game {
        // The layout is the next game's: a move waits for it.
        sheet.line_as(Tone::Muted, tr!("kermis.global.team.next_game"));
    }
    let overview = shows_overview(&lineup);
    let picking = picks_others(state, viewer);
    let target = mover_target(state, viewer, picked);
    // What to do next, for a viewer who picks: each page says it its way.
    let hint = match (page, overview, picked) {
        (Page::Team(_), _, Some(picked)) => tr!("kermis.global.menu.players_picked_target", name = host.name(picked)),
        (Page::Team(_), _, None) => tr!("kermis.global.menu.players_target_hint"),
        (_, true, Some(picked)) => tr!("kermis.global.menu.players_picked_open", name = host.name(picked)),
        (_, true, None) => tr!("kermis.global.menu.players_open_hint"),
        (_, false, Some(picked)) => tr!("kermis.global.menu.players_picked", name = host.name(picked)),
        (_, false, None) => tr!("kermis.global.menu.players_pick_hint"),
    };
    if picking {
        sheet.line_as(Tone::Muted, hint);
    } else if let Err(refusal) = team_layout::may_move(state, viewer, viewer) {
        // Why there is nothing to press.
        sheet.line_as(Tone::Muted, team_layout::refused(refusal));
    } else if page == Page::Players && overview {
        // A player who moves themself does it on a team's page.
        sheet.line_as(Tone::Muted, tr!("kermis.global.menu.players_open_hint"));
    }
    let board = Board { state, host, viewer, picking, picked, target, lineup: &lineup };
    match page {
        Page::Team(slot) => board.team(&mut sheet, slot, team_page),
        _ if overview => board.overview(&mut sheet),
        _ => board.columns(&mut sheet),
    }
    sheet
}

/// What the Players pages' grids are drawn from, as `viewer` sees them.
struct Board<'a> {
    state: &'a State,
    host: &'a dyn Host,
    viewer: PlayerId,
    /// Whether the viewer picks names to move ([`picks_others`]).
    picking: bool,
    picked: Option<PlayerId>,
    /// Whom the viewer's moves move ([`mover_target`]).
    target: Option<PlayerId>,
    lineup: &'a [(u8, Vec<PlayerId>)],
}

impl Board<'_> {
    /// A team's heading words: its name and how many it has.
    fn heading(slot: u8, count: usize) -> Text {
        tr!("kermis.global.menu.players_team", team = team_layout::team_name(slot), count = count)
    }

    /// A team's colour.
    fn color(slot: u8) -> Color {
        PALETTE[usize::from(slot) - 1]
    }

    /// A member's cell: a name to pick when the rule lets the viewer move
    /// them and the viewer picks, else the name alone.
    fn member(&self, member: PlayerId) -> SheetButton {
        let name = Text::plain(self.host.name(member));
        if self.picking && team_layout::may_move(self.state, self.viewer, member).is_ok() {
            let kind = FormButtonKind::Pick { picked: self.picked == Some(member) };
            SheetButton::new(format!("{PICK_BUTTON}{}", member.raw()), name, false).kind(kind)
        } else {
            SheetButton::new(format!("name.{}", member.raw()), name, false).kind(FormButtonKind::Label)
        }
    }

    /// The slot the player to move is on, if anybody is to move.
    fn from(&self) -> Option<u8> {
        let target = self.target?;
        self.lineup.iter().find(|(_, members)| members.contains(&target)).map(|(slot, _)| *slot)
    }

    /// A column per team, row by row: the headings, the members (each
    /// column as long as the longest, at least a row), then the moves.
    fn columns(&self, sheet: &mut Sheet) {
        sheet.columns = self.lineup.len() as u8;
        for (slot, members) in self.lineup {
            let heading = SheetButton::new(format!("{TEAM_BUTTON}{slot}"), Self::heading(*slot, members.len()), false);
            sheet.buttons.push(SheetButton { color: Some(Self::color(*slot)), ..heading.kind(FormButtonKind::Label) });
        }
        let rows = self.lineup.iter().map(|(_, members)| members.len()).max().unwrap_or(0).max(1);
        for at in 0..rows {
            for (slot, members) in self.lineup {
                sheet.buttons.push(match members.get(at) {
                    Some(&member) => self.member(member),
                    None => blank(format!("empty.{slot}.{at}")),
                });
            }
        }
        // Under every team but the one the player to move is on.
        if self.target.is_some() {
            let from = self.from();
            let label = if self.picking {
                tr!("kermis.global.menu.players_move_here")
            } else {
                tr!("kermis.global.menu.players_here")
            };
            for (slot, _) in self.lineup {
                sheet.buttons.push(if Some(*slot) == from {
                    blank(format!("stay.{slot}"))
                } else {
                    SheetButton::new(format!("{MOVE_BUTTON}{slot}"), label.clone(), false)
                });
            }
        }
    }

    /// A card per team, [`CARDS_A_ROW`] a row: its heading, which opens its
    /// page and lists every member on hover; its first [`CARD_MEMBERS`]
    /// members, empty rows keeping the cards in line; and how many more,
    /// on a row the cards of a row have only when one of them has more.
    fn overview(&self, sheet: &mut Sheet) {
        sheet.columns = CARDS_A_ROW as u8;
        for (row, cards) in self.lineup.chunks(CARDS_A_ROW).enumerate() {
            let card = |at: usize| cards.get(at);
            let place = |line: usize, at: usize| format!("empty.{row}.{line}.{at}");
            for at in 0..CARDS_A_ROW {
                sheet.buttons.push(match card(at) {
                    Some((slot, members)) => {
                        let heading = SheetButton::new(
                            format!("{TEAM_BUTTON}{slot}"),
                            Self::heading(*slot, members.len()),
                            false,
                        );
                        SheetButton { color: Some(Self::color(*slot)), ..heading.tooltip(names(self.host, members)) }
                    }
                    None => blank(place(0, at)),
                });
            }
            for line in 0..CARD_MEMBERS {
                for at in 0..CARDS_A_ROW {
                    sheet.buttons.push(match card(at).and_then(|(_, members)| members.get(line)) {
                        Some(&member) => SheetButton::new(
                            format!("name.{}", member.raw()),
                            Text::plain(self.host.name(member)),
                            false,
                        )
                        .kind(FormButtonKind::Label),
                        None => blank(place(line + 1, at)),
                    });
                }
            }
            if cards.iter().any(|(_, members)| members.len() > CARD_MEMBERS) {
                for at in 0..CARDS_A_ROW {
                    sheet.buttons.push(match card(at).map(|(_, members)| members.len()) {
                        Some(count) if count > CARD_MEMBERS => SheetButton::new(
                            place(CARD_MEMBERS + 1, at),
                            tr!("kermis.global.menu.players_more", count = count - CARD_MEMBERS),
                            false,
                        )
                        .kind(FormButtonKind::Note),
                        _ => blank(place(CARD_MEMBERS + 1, at)),
                    });
                }
            }
        }
    }

    /// One team's page: its members, [`TEAM_PAGE_COLUMNS`] a row and
    /// [`TEAM_PAGE_MEMBERS`] a page; the teams to move the picked player to
    /// in their colours, or for a viewer who moves only themself, Join on a
    /// team that is not theirs; the pager when the names take more than a
    /// page; back to the overview.
    fn team(&self, sheet: &mut Sheet, slot: u8, team_page: usize) {
        let members = members_of(self.lineup, slot).unwrap_or_default();
        let pages = team_pages(members);
        sheet.title = match pages {
            1 => Self::heading(slot, members.len()),
            _ => tr!(
                "kermis.global.menu.players_team_paged",
                team = team_layout::team_name(slot),
                count = members.len(),
                page = team_page + 1,
                pages = pages,
            ),
        };
        sheet.back_label = Some(tr!("kermis.global.menu.players_all_teams"));
        sheet.columns = TEAM_PAGE_COLUMNS as u8;
        let shown = members.chunks(TEAM_PAGE_MEMBERS).nth(team_page).unwrap_or_default();
        if shown.is_empty() {
            let nobody = SheetButton::new("nobody", tr!("kermis.global.team.nobody"), false);
            sheet.buttons.push(nobody.kind(FormButtonKind::Note));
        }
        sheet.buttons.extend(shown.iter().map(|&member| self.member(member)));
        fill_row(sheet, "empty.names");
        if self.target.is_some() {
            let from = self.from();
            let targets: Vec<SheetButton> = if self.picking {
                // Every team but the one the picked player is on.
                (self.lineup.iter().filter(|(other, _)| Some(*other) != from))
                    .map(|(other, members)| {
                        let label = tr!(
                            "kermis.global.menu.players_target",
                            team = team_layout::team_name(*other),
                            count = members.len()
                        );
                        let button = SheetButton::new(format!("{MOVE_BUTTON}{other}"), label, false);
                        SheetButton { color: Some(Self::color(*other)), ..button }
                    })
                    .collect()
            } else if from != Some(slot) {
                let button =
                    SheetButton::new(format!("{MOVE_BUTTON}{slot}"), tr!("kermis.global.menu.players_join"), false);
                vec![SheetButton { color: Some(Self::color(slot)), ..button }]
            } else {
                Vec::new()
            };
            sheet.buttons.extend(targets);
            fill_row(sheet, "empty.targets");
        }
        if pages > 1 {
            let arrow = |id: &str, label: &'static str| SheetButton::new(id, Text::plain(label), false);
            // The arrows in the middle columns.
            sheet.buttons.push(blank("empty.pager.0".to_string()));
            sheet.buttons.push(arrow(MEMBERS_PREV, "\u{2039}"));
            sheet.buttons.push(arrow(MEMBERS_NEXT, "\u{203A}"));
            fill_row(sheet, "empty.pager");
        }
    }
}

/// An empty place in a grid, keeping its rows in line.
fn blank(id: String) -> SheetButton {
    SheetButton::new(id, Text::plain(""), false).kind(FormButtonKind::Label)
}

/// The grid's last row filled with empty places to its end, ids from
/// `prefix`.
fn fill_row(sheet: &mut Sheet, prefix: &str) {
    let columns = usize::from(sheet.columns.max(1));
    while !sheet.buttons.len().is_multiple_of(columns) {
        let id = format!("{prefix}.{}", sheet.buttons.len() % columns);
        sheet.buttons.push(blank(id));
    }
}
