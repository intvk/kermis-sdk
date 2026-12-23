//! The room menu's pages of modes: the ones to pick from, and those the
//! owner made (`own_modes.rs`), to save, name, give away and take. What a
//! press asks for, the answer brings: a page that asked stays as it is, with
//! what was typed on it, until whoever keeps the modes has said what came of
//! it ([`own_mode_answered`]).

use super::*;
use crate::own_modes::OwnModeAnswer;

/// The Room page's button that saves the settings, and the pages it opens.
pub(super) const SAVE: &str = "save";
/// The page of a new mode's name, and the button to it.
pub(super) const NEW: &str = "new";
/// Give the mode played the settings as they are.
const UPDATE: &str = "update";
/// The list of one's own modes, and its button on the Modes page.
pub(super) const MINE: &str = "mine";
/// One of them there, and to pick on the Modes page: `own.<code>`. Its page's
/// id likewise.
pub(super) const OWN: &str = "own.";
/// A mode's code, on its page.
const COPY: &str = "copy";
pub(super) const RENAME: &str = "rename";
pub(super) const DELETE: &str = "delete";
/// The page where a code is entered, and its button.
pub(super) const TAKE: &str = "take";
/// The heading over one's own modes.
const HEADING: &str = "heading";
/// The one input of a page that takes text.
const TYPED: &str = "typed";

/// How long a page that asked waits for the answer before a press asks again,
/// in ticks: five seconds, long past any answer there will be.
const ASKED_FOR: u64 = 100;

/// The longest a code may be as typed: whoever takes it knows how long one
/// is, and this only leaves room for the separator and stray spaces.
const LONGEST_CODE: usize = 16;

/// The most values named of a mode in a line: one tuned throughout would fill
/// the screen.
const VALUES_NAMED: usize = 8;

/// What a press on one of these pages did.
#[derive(Default)]
pub(super) struct Pressed {
    /// The page to go to.
    pub page: Option<Page>,
    pub ask: Option<OwnModeAsk>,
    /// Said on the page: why nothing was done.
    pub refused: Option<Text>,
}

impl Pressed {
    fn go(page: Page) -> Self {
        Pressed { page: Some(page), ..Default::default() }
    }

    fn ask(ask: OwnModeAsk) -> Self {
        Pressed { ask: Some(ask), ..Default::default() }
    }
}

impl Page {
    /// Whether it is one of the owner's modes', which nobody else has.
    pub(super) fn is_owners(self) -> bool {
        matches!(self, Page::Save | Page::New | Page::Mine | Page::Own | Page::Rename | Page::Delete | Page::Take)
    }

    /// Whether something is typed on it, which drawing it again would lose.
    pub(super) fn takes_text(self) -> bool {
        matches!(self, Page::New | Page::Rename | Page::Take)
    }
}

/// Whether this player keeps modes of their own here: the owner of a room
/// that has one, told of their modes.
pub(crate) fn keeps(state: &State, player: PlayerId) -> bool {
    state.is_named_owner(player) && state.settings.as_ref().is_some_and(|live| live.owned.is_some())
}

/// The modes are others by now: the open pages are drawn again at the end of
/// the tick's presses.
pub(crate) fn own_modes_changed(state: &mut State) {
    state.room_menus.stale = true;
}

/// What came of what this player asked of their modes: said on the page that
/// asked. `false` if it is gone, and the host says it its own way.
pub(crate) fn own_mode_answered(state: &mut State, player: PlayerId, answer: &OwnModeAnswer) -> bool {
    if let (Some(live), Some(code)) = (&mut state.settings, &answer.plays) {
        live.now_plays(code);
    }
    own_modes_changed(state);
    let Some(open) = state.room_menus.get_mut(player) else { return false };
    if open.asked.take().is_none() {
        return false;
    }
    if answer.done {
        open.typed.clear();
        open.page = match open.page {
            Page::Rename => Page::Own,
            Page::Delete => Page::Mine,
            Page::Take => Page::Modes,
            _ => Page::Room,
        };
    }
    open.notice.push((if answer.done { Tone::Success } else { Tone::Failure }, answer.words.clone()));
    open.unsaid = true;
    true
}

impl Open {
    /// Whether the page has asked and still waits: a press asks no second
    /// time.
    pub(super) fn waits(&self, tick: u64) -> bool {
        self.asked.is_some_and(|since| tick < since + ASKED_FOR)
    }

    /// A press on one of the owner's pages.
    pub(super) fn own_pressed(&mut self, live: &Live, answer: &FormAnswer, button: &str) -> Pressed {
        let typed = answer.values.iter().find_map(|(key, value)| match value {
            FormValue::Text(text) if key == TYPED => Some(text.clone()),
            _ => None,
        });
        if let Some(typed) = &typed {
            self.typed.clone_from(typed);
        }
        let own = self.own.as_deref().and_then(|code| live.own(code));
        match (self.page, button, typed) {
            (Page::Save | Page::New, BACK, _) => Pressed::go(Page::Room),
            (Page::Mine | Page::Take, BACK, _) => Pressed::go(Page::Modes),
            (Page::Own, BACK, _) => Pressed::go(Page::Mine),
            (Page::Rename | Page::Delete, BACK, _) => Pressed::go(Page::Own),
            (Page::Save, UPDATE, _) => match live.playing() {
                Some(own) => {
                    Pressed::ask(OwnModeAsk::Update { code: own.code.clone(), settings: live.start_settings() })
                }
                None => Pressed::go(Page::Room),
            },
            (Page::Save, NEW, _) => live.new_mode(),
            (Page::New, SAVE, Some(name)) => Pressed::ask(OwnModeAsk::Save { name, settings: live.start_settings() }),
            (Page::Take, TAKE, Some(code)) => Pressed::ask(OwnModeAsk::Take { code }),
            (Page::Mine, button, _) => {
                let Some(own) = button.strip_prefix(OWN).and_then(|code| live.own(code)) else {
                    return Pressed::default();
                };
                self.own = Some(own.code.clone());
                Pressed::go(Page::Own)
            }
            (Page::Own, RENAME, _) => {
                self.typed = own.map(|own| own.name.clone()).unwrap_or_default();
                Pressed::go(Page::Rename)
            }
            (Page::Own, DELETE, _) => Pressed::go(Page::Delete),
            (Page::Rename, SAVE, Some(name)) => match own {
                Some(own) => Pressed::ask(OwnModeAsk::Rename { code: own.code.clone(), name }),
                None => Pressed::go(Page::Mine),
            },
            (Page::Delete, DELETE, _) => match own {
                Some(own) => Pressed::ask(OwnModeAsk::Delete { code: own.code.clone() }),
                None => Pressed::go(Page::Mine),
            },
            _ => Pressed::default(),
        }
    }

    /// The page as the modes now stand: one of a mode that is gone, or of
    /// changes that are, is no page to stay on.
    pub(super) fn settle_own(&mut self, live: &Live) {
        let own = self.own.as_deref().and_then(|code| live.own(code));
        let page = match self.page {
            Page::Own | Page::Rename | Page::Delete if own.is_none() => Page::Mine,
            Page::Save if live.playing().is_none() || live.by_hand() == 0 => Page::Room,
            page => page,
        };
        let page = if page == Page::Mine && live.own_modes().is_empty() { Page::Modes } else { page };
        if page != self.page {
            (self.page, self.asked) = (page, None);
            self.typed.clear();
        }
    }

    /// One of the owner's pages.
    pub(super) fn own_page(&self, live: &Live) -> Sheet {
        let own = self.own.as_deref().and_then(|code| live.own(code));
        match (self.page, own) {
            (Page::Save, _) => live.save_page(),
            (Page::New, _) => live.name_page(tr!("kermis.global.menu.mode_new_title"), &self.typed),
            (Page::Take, _) => take_page(&self.typed),
            (Page::Rename, Some(own)) => live.name_page(Text::plain(own.name.clone()), &self.typed),
            (Page::Own, Some(own)) => live.own_mode_page(own),
            (Page::Delete, Some(own)) => delete_page(own),
            _ => live.mine_page(),
        }
    }
}

/// A page whose one thing to do is a text to type and a button that sends it.
fn text_page(title: Text, hint: Text, label: Text, typed: &str, longest: usize, button: SheetButton) -> Sheet {
    let mut page = Sheet::new(title);
    page.back = true;
    page.columns = 1;
    page.line_as(Tone::Muted, hint.clone());
    page.inputs.push(SheetInput {
        key: TYPED.to_string(),
        label,
        doc: hint,
        kind: SheetInputKind::Ready(FormInputKind::Text { value: typed.to_string(), longest }),
        note: None,
    });
    page.buttons.push(button);
    page
}

/// The page where somebody's code is entered.
fn take_page(typed: &str) -> Sheet {
    let button = SheetButton::new(TAKE, tr!("kermis.global.menu.mode_take"), true);
    let (title, hint) = (tr!("kermis.global.menu.mode_take_title"), tr!("kermis.global.menu.mode_take_hint"));
    text_page(title, hint, tr!("kermis.global.menu.mode_code"), typed, LONGEST_CODE, button)
}

/// Whether to delete a mode.
fn delete_page(own: &Own) -> Sheet {
    let mut page = Sheet::new(tr!("kermis.global.menu.mode_delete_title"));
    page.back = true;
    page.columns = 1;
    page.line(tr!("kermis.global.menu.mode_delete_confirm", mode = Text::plain(own.name.clone())));
    page.buttons.push(SheetButton::new(DELETE, tr!("kermis.global.menu.mode_delete"), false));
    page
}

impl Live {
    /// To the page of a new mode's name, if there is room for one.
    pub(super) fn new_mode(&self) -> Pressed {
        match &self.owned {
            Some(owned) if owned.modes.len() < owned.most => Pressed::go(Page::New),
            Some(owned) => Pressed {
                refused: Some(tr!("kermis.global.menu.mode_too_many", most = owned.most)),
                ..Default::default()
            },
            None => Pressed::default(),
        }
    }

    /// Where Save on the Room page goes: a mode of the owner's that is played
    /// may be meant itself.
    pub(super) fn save(&self) -> Pressed {
        if self.playing().is_some() { Pressed::go(Page::Save) } else { self.new_mode() }
    }

    /// Whether there is a mode to pick, or a way to one.
    pub(super) fn has_modes(&self, keeps: bool) -> bool {
        self.presets.len() > 1 || !self.own_modes().is_empty() || keeps
    }

    /// What a mode is, in a line: the values it gives that the game's own
    /// defaults do not have, or that it is those.
    pub(super) fn mode_is(&self, mode: &Played) -> Text {
        let values = mode.own.as_deref().and_then(|code| self.own(code)).map_or(&[][..], |own| &own.values);
        let target = self.target(mode.preset, values);
        let named: Vec<Text> = self
            .specs()
            .iter()
            .filter_map(|spec| {
                let value = target.get(spec.key).filter(|value| self.defaults.get(spec.key) != Some(*value))?;
                let label = self.label(&format!("setting.{}", spec.key));
                Some(tr!("kermis.global.menu.value", label = label, value = self.value_text(spec, value)))
            })
            .collect();
        // A game's own mode is a few values, its host's any.
        let most = if mode.own.is_some() { VALUES_NAMED } else { named.len() };
        let left = named.len().saturating_sub(most);
        let more = (left > 0).then(|| tr!("kermis.global.menu.mode_more", count = left));
        let what = joined(named.into_iter().take(most).chain(more), |list, more| {
            tr!("kermis.global.menu.list", list = list, more = more)
        })
        .unwrap_or_else(|| tr!("kermis.global.menu.mode_plain"));
        tr!("kermis.global.menu.mode_is", preset = self.mode_name(mode), what = what)
    }

    /// The game's modes.
    fn games_modes(&self) -> impl Iterator<Item = Played> {
        (0..self.presets.len()).map(|preset| Played { preset, own: None })
    }

    /// What each of the game's modes is, and the one played, a line each.
    pub(super) fn modes_docs(&self) -> Vec<Text> {
        let own = self.playing().map(Own::played);
        self.games_modes().chain(own).map(|mode| self.mode_is(&mode)).collect()
    }

    /// The Modes page: an entry per mode, the one played marked, the game's
    /// first; `keeps` for who has a way to others.
    pub(super) fn modes_page(&self, keeps: bool) -> Sheet {
        let mut page = Sheet::new(tr!("kermis.global.menu.modes_title", game = self.label("title")));
        page.back = true;
        page.columns = 1;
        page.line_as(Tone::Muted, tr!("kermis.global.menu.modes_hint"));
        page.line_as(Tone::Muted, tr!("kermis.global.menu.mode_doc"));
        let entry = |id: String, mode: Played| {
            let picked = mode == self.played;
            SheetButton::new(id, self.mode_name(&mode), false)
                .kind(FormButtonKind::Pick { picked })
                .tooltip(self.mode_is(&mode))
        };
        for (mode, preset) in self.games_modes().zip(&self.presets) {
            page.buttons.push(entry(format!("{MODE_BUTTON}{}", preset.id()), mode));
        }
        if !self.own_modes().is_empty() {
            let heading = SheetButton::new(HEADING, tr!("kermis.global.menu.my_modes"), false);
            page.buttons.push(heading.kind(FormButtonKind::Label).color(Color::Gray));
        }
        for own in self.own_modes() {
            page.buttons.push(entry(format!("{OWN}{}", own.code), own.played()));
        }
        if keeps {
            if !self.own_modes().is_empty() {
                page.buttons.push(SheetButton::new(MINE, tr!("kermis.global.menu.mode_mine"), false));
            }
            page.buttons.push(SheetButton::new(TAKE, tr!("kermis.global.menu.mode_enter"), false));
        }
        page
    }

    /// The mode a button of the Modes page plays.
    pub(super) fn mode_of(&self, button: &str) -> Option<Played> {
        if let Some(code) = button.strip_prefix(OWN) {
            return self.own(code).map(Own::played);
        }
        let id = button.strip_prefix(MODE_BUTTON)?;
        let preset = self.presets.iter().position(|preset| preset.id() == id)?;
        Some(Played { preset, own: None })
    }

    /// Whether the settings go into the mode played or a new one.
    fn save_page(&self) -> Sheet {
        let mut page = Sheet::new(tr!("kermis.global.menu.mode_save_title"));
        page.back = true;
        page.columns = 1;
        let mode = self.mode_name(&self.played);
        page.line(tr!("kermis.global.menu.mode_save_which", mode = mode, count = self.by_hand()));
        page.buttons.push(SheetButton::new(UPDATE, tr!("kermis.global.menu.mode_update"), true));
        page.buttons.push(SheetButton::new(NEW, tr!("kermis.global.menu.mode_save_new"), false));
        page
    }

    /// The page that takes a mode's name.
    fn name_page(&self, title: Text, typed: &str) -> Sheet {
        let longest = self.owned.as_ref().map_or(0, |owned| owned.longest_name);
        let hint = tr!("kermis.global.menu.mode_name_hint", most = longest);
        let button = SheetButton::new(SAVE, tr!("kermis.global.menu.mode_save"), true);
        text_page(title, hint, tr!("kermis.global.menu.mode_name"), typed, longest, button)
    }

    /// The owner's modes, each a way to its page.
    fn mine_page(&self) -> Sheet {
        let mut page = Sheet::new(tr!("kermis.global.menu.my_modes"));
        page.back = true;
        page.columns = 1;
        page.line_as(Tone::Muted, tr!("kermis.global.menu.mode_mine_hint"));
        for own in self.own_modes() {
            let entry = SheetButton::new(format!("{OWN}{}", own.code), Text::plain(own.name.clone()), false);
            page.buttons.push(entry.kind(FormButtonKind::Pick { picked: false }).tooltip(self.mode_is(&own.played())));
        }
        page
    }

    /// One of the owner's modes: what it is, its code, and what can be done
    /// with it.
    fn own_mode_page(&self, own: &Own) -> Sheet {
        let mut page = Sheet::new(Text::plain(own.name.clone()));
        page.back = true;
        page.line(self.mode_is(&own.played()));
        page.line(Text::plain(""));
        let code = Text::plain(own.shown_code.clone());
        page.line_as(Tone::Muted, tr!("kermis.global.menu.mode_code_hint", code = code.clone()));
        let code = SheetButton::new(COPY, code, false).copies();
        page.row(vec![code.tooltip(tr!("kermis.global.room.discord.copy"))]);
        page.row(vec![
            SheetButton::new(RENAME, tr!("kermis.global.menu.mode_rename"), false),
            SheetButton::new(DELETE, tr!("kermis.global.menu.mode_delete_ask"), false),
        ]);
        page
    }
}
