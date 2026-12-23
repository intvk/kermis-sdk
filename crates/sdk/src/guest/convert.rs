//! The SDK's values as `wit/game.wit` has them, and what the room sends as
//! the SDK has it.
//!
//! Every struct is taken apart by its fields and every enum matched without
//! a catch-all: a field added to either side does not build until it
//! crosses.

use kermis_lang::{Lang, PerLang, Text};

use super::bindings::kermis::game::types;
use super::calls::Outside;
use crate::*;

crate::__same_enums!(types);

pub(super) fn per_lang(words: types::Words) -> PerLang<String> {
    PerLang::from_list(words).expect("the room says a thing in every language it named")
}

/// Every language's version, turned into the boundary's.
pub(super) fn versions<T, U>(versions: &PerLang<T>, turn: impl Fn(&T) -> U) -> Vec<U> {
    versions.iter().map(|(_, version)| turn(version)).collect()
}

/// A player's language: the room has none but those it named.
pub(super) fn lang(lang: types::Lang) -> Lang {
    Lang::at(usize::from(lang)).unwrap_or_default()
}

pub(super) fn text(words: types::Words) -> Text {
    Text::per_lang(per_lang(words))
}

pub(super) fn words(words: &PerLang<String>) -> types::Words {
    versions(words, String::clone)
}

/// A text the SDK has rendered already ([`Text::as_str`]).
fn rendered(text: &Text) -> String {
    text.as_str().to_string()
}

// --- To the room -------------------------------------------------------------

pub(super) fn pos(at: Pos) -> types::Pos {
    types::Pos { x: at.x, y: at.y, z: at.z }
}

pub(super) fn block_pos(at: BlockPos) -> types::BlockPos {
    types::BlockPos { x: at.x, y: at.y, z: at.z }
}

fn region(region: Region) -> types::Region {
    types::Region { min: pos(region.min), max: pos(region.max) }
}

pub(super) fn look((yaw, pitch): (f32, f32)) -> types::Look {
    types::Look { yaw, pitch }
}

pub(super) fn audience(to: Audience) -> types::Audience {
    match to {
        Audience::All => types::Audience::All,
        Audience::Player(player) => types::Audience::Player(player.raw()),
        Audience::Lang(lang) => types::Audience::Reads(lang.index() as types::Lang),
    }
}

pub(super) fn answer(answer: &Answer) -> types::Answer {
    let span = |span: &Span| match span {
        Span::Words(words) => types::Span::Words(words.clone()),
        Span::Name(name) => types::Span::Name(name.clone()),
    };
    let lines = answer.lines.iter().map(|line| line.spans.iter().map(span).collect());
    types::Answer { mark: mark_out(answer.mark), lines: lines.collect() }
}

pub(super) fn title(title: &Title) -> types::Title {
    types::Title {
        title: rendered(&title.title),
        subtitle: rendered(&title.subtitle),
        fade_in: title.fade_in.0,
        stay: title.stay.0,
        fade_out: title.fade_out.0,
        color: title.color.map(color_out),
        bold: title.bold,
        subtitle_color: title.subtitle_color.map(color_out),
        subtitle_bold: title.subtitle_bold,
        banner: title.banner.map(banner_out),
        only_without_pack: title.only_without_pack,
    }
}

fn hud_parts(parts: &[HudPart]) -> Vec<types::HudPart> {
    let part = |part: &HudPart| match part {
        HudPart::Text { text, color } => {
            types::HudPart::Text(types::Colored { text: text.clone(), color: color.map(color_out) })
        }
        HudPart::Icon(icon) => types::HudPart::Icon(icon_out(*icon)),
        HudPart::Gap(px) => types::HudPart::Gap(*px),
        HudPart::Panel(width) => types::HudPart::Panel(*width),
        HudPart::Ribbon(width) => types::HudPart::Ribbon(*width),
        HudPart::Face { player, color } => {
            types::HudPart::Face(types::Face { player: player.raw(), color: color.map(color_out) })
        }
    };
    parts.iter().map(part).collect()
}

pub(super) fn hud_line(line: &HudLine) -> types::HudLine {
    types::HudLine {
        parts: hud_parts(&line.parts),
        height: hud_height_out(line.height),
        // The line for a client without the pack is parts alone: the height
        // is the pack's, and such a line has no other of its own.
        without_pack: line.without_pack.as_ref().map(|plain| hud_parts(&plain.parts)),
    }
}

pub(super) fn notice(notice: &Notice) -> types::Notice {
    types::Notice {
        icon: match &notice.icon {
            NoticeIcon::Head(player) => types::NoticeIcon::Head(player.raw()),
            NoticeIcon::Item(own) => types::NoticeIcon::Item(item(own)),
        },
        sign: notice.sign.map(notice_sign_out),
        line: rendered(&notice.line),
        without_pack: rendered(&notice.without_pack),
    }
}

pub(super) fn sidebar(sidebar: &Sidebar) -> types::Sidebar {
    types::Sidebar {
        title: sidebar.title.clone(),
        lines: sidebar.lines.iter().map(hud_line).collect(),
        scores: sidebar.scores.iter().map(hud_line).collect(),
    }
}

pub(super) fn tab_row(row: &TabRow) -> types::TabRow {
    types::TabRow { player: row.player.raw(), score: row.score, out: row.out }
}

pub(super) fn sound(sound: &Sound) -> types::Sound {
    types::Sound {
        name: sound.name.to_string(),
        volume: sound.volume,
        pitch: sound.pitch,
        without_pack: sound.without_pack.as_ref().map(|name| name.to_string()),
    }
}

pub(super) fn bossbar(bar: &Bossbar) -> types::Bossbar {
    types::Bossbar {
        title: hud_line(&bar.title),
        progress: bar.progress,
        color: bossbar_color_out(bar.color),
        style: bossbar_style_out(bar.style),
    }
}

pub(super) fn team_look(look: &TeamLook) -> types::TeamLook {
    types::TeamLook { id: look.id.clone(), name: words(&look.name), color: color_out(look.color) }
}

pub(super) fn intro_screen(screen: &IntroScreen) -> types::IntroScreen {
    let side = |side: &IntroSide| types::IntroSide {
        color: color_out(side.color),
        name: side.name.as_ref().map(words),
        members: side.members.iter().map(|player| player.raw()).collect(),
    };
    types::IntroScreen {
        sides: screen.sides.iter().map(side).collect(),
        caption: words(&screen.caption),
        length: screen.length.0,
    }
}

pub(super) fn mannequin(mannequin: &Mannequin) -> types::Mannequin {
    types::Mannequin {
        at: pos(mannequin.at),
        look: look((mannequin.yaw, mannequin.pitch)),
        skin: match &mannequin.skin {
            Skin::Plain => types::Skin::Plain,
            Skin::Of(player) => types::Skin::Of(player.raw()),
            Skin::Account(name) => types::Skin::Account(name.clone()),
        },
        name: mannequin.name.clone(),
        description: mannequin.description.clone(),
        scale: mannequin.scale,
    }
}

pub(super) fn camera(camera: &Camera) -> types::Camera {
    match camera {
        Camera::Mannequin(id) => types::Camera::Mannequin(id.clone()),
        Camera::At { at, yaw, pitch } => {
            types::Camera::At(types::Viewpoint { at: pos(*at), look: look((*yaw, *pitch)) })
        }
    }
}

fn names(blocks: &[Block]) -> Vec<String> {
    blocks.iter().map(|block| block.name().to_string()).collect()
}

pub(super) fn item(item: &Item) -> types::Item {
    types::Item { id: item.id.to_string(), count: item.count, can_break: names(item.can_break) }
}

pub(super) fn scenery(scenery: &Scenery) -> types::Scenery {
    types::Scenery {
        theme: scenery.theme.name().to_string(),
        seed: scenery.seed,
        radius: scenery.radius,
        below: scenery.below,
    }
}

fn block_rule(rule: BlockRule) -> types::BlockRule {
    match rule {
        BlockRule::Nothing => types::BlockRule::Nothing,
        BlockRule::Everything => types::BlockRule::Everything,
        BlockRule::Only(blocks) => types::BlockRule::Only(names(blocks)),
        BlockRule::Except(blocks) => types::BlockRule::Except(names(blocks)),
    }
}

pub(super) fn rules(rules: &Rules) -> types::Rules {
    let Rules {
        break_blocks,
        place_blocks,
        instant_break,
        pvp,
        damage,
        fall_damage,
        hunger,
        regeneration,
        knockback,
        push_players,
        drop_items,
        pickup_items,
        move_inventory,
        held_slots,
        no_attack_cooldown,
        friendly_fire,
        respawn,
        freeze_players,
        void_below,
        bounds,
        arena,
        game_mode,
        time,
        weather,
    } = rules.clone();
    types::Rules {
        break_blocks: block_rule(break_blocks),
        place_blocks: block_rule(place_blocks),
        instant_break,
        pvp,
        damage,
        fall_damage,
        hunger,
        regeneration,
        knockback,
        push_players,
        drop_items,
        pickup_items,
        move_inventory,
        held_slots: held_slots.map(|slots| slots.into_inner()),
        no_attack_cooldown,
        friendly_fire,
        respawn: respawn_out(respawn),
        freeze_players,
        void_below,
        bounds: bounds.map(region),
        arena: arena.map(region),
        game_mode: game_mode_out(game_mode),
        time: time_out(time),
        weather: weather_out(weather),
    }
}

pub(super) fn hit(hit: &Hit) -> types::Hit {
    types::Hit {
        player: hit.player.raw(),
        cause: damage_cause_out(hit.cause),
        amount: hit.amount,
        attacker: hit.attacker.map(PlayerId::raw),
    }
}

pub(super) fn menu(menu: &Menu) -> types::Menu {
    let option = |option: &MenuOption| types::Choice { id: option.id.clone(), label: rendered(&option.label) };
    types::Menu {
        id: menu.id.clone(),
        title: rendered(&menu.title),
        options: menu.options.iter().map(option).collect(),
    }
}

pub(super) fn screen(screen: &Screen) -> types::Screen {
    types::Screen {
        id: screen.id.clone(),
        title: screen.title.clone(),
        width: screen.width,
        rows: screen.rows,
        elements: screen.elements.iter().map(element).collect(),
    }
}

fn element(element: &Element) -> types::Element {
    use types::ElementKind as Kind;
    let kind = match element.clone() {
        Element::Panel { x: _, row: _, width, rows } => Kind::Panel(types::PanelElement { width, rows }),
        Element::Text { x: _, row: _, text, color } => Kind::Text(types::Colored { text, color: color.map(color_out) }),
        Element::Icon { x: _, row: _, icon } => Kind::Icon(icon_out(icon)),
        Element::Button { x: _, row: _, width, id, label, tooltip, look } => Kind::Button(types::ButtonElement {
            width,
            id,
            label,
            tooltip,
            look: match look {
                ButtonLook::Plain => types::ButtonLook::Plain,
                ButtonLook::Quiet => types::ButtonLook::Quiet,
                ButtonLook::Main => types::ButtonLook::Main,
                ButtonLook::MainOff => types::ButtonLook::MainOff,
                ButtonLook::Opens(link) => types::ButtonLook::Opens(link_out(link)),
                ButtonLook::Copies => types::ButtonLook::Copies,
            },
        }),
        Element::Toggle { x: _, row: _, id, label, on, tooltip } => {
            Kind::Toggle(types::ToggleElement { id, label, on, tooltip })
        }
        Element::Segmented { x: _, row: _, id, label, options, selected, tooltip } => {
            Kind::Segmented(types::SegmentedElement { id, label, options, selected: selected as u32, tooltip })
        }
        Element::Cells { x: _, row: _, id, label, min, max, value, cell, text, tips, tooltip } => {
            Kind::Cells(types::CellsElement { id, label, min, max, value, cell, text, tips, tooltip })
        }
        Element::Stepper { x: _, row: _, id, label, min, max, step, value, text, bar, tooltip } => {
            let bar = bar.map(|Bar { every, cell, tips }| types::Bar { every, cell, tips });
            Kind::Stepper(types::StepperElement { id, label, min, max, step, value, text, bar, tooltip })
        }
        Element::Chips { x: _, row: _, id, label, options, tooltip } => {
            Kind::Chips(types::ChipsElement { id, label, options, tooltip })
        }
        Element::Field { x: _, row: _, width, id, label, text, max_chars, tooltip } => {
            Kind::Field(types::FieldElement { width, id, label, text, max_chars, tooltip })
        }
        Element::Info { x: _, row: _, tooltip } => Kind::Info(tooltip),
        Element::Tile { x: _, row: _, width, id, label, look, tooltip } => Kind::Tile(types::TileElement {
            width,
            id,
            label,
            look: match look {
                TileLook::Entry => types::TileLook::Entry,
                TileLook::Picked => types::TileLook::Picked,
                TileLook::Empty => types::TileLook::Empty,
                TileLook::Note => types::TileLook::Note,
                TileLook::Heading(color) => types::TileLook::Heading(color_out(color)),
            },
            tooltip,
        }),
    };
    types::Element { x: element.x(), row: element.row(), kind }
}

fn form_line(line: &FormLine) -> types::FormLine {
    types::FormLine { text: line.text.clone(), tone: tone_out(line.tone), repeat: line.repeat, doc: line.doc.clone() }
}

fn form_input(input: &FormInput) -> types::FormInput {
    let kind = match input.kind.clone() {
        FormInputKind::Toggle { on } => types::FormInputKind::Toggle(on),
        FormInputKind::Number { min, max, step, value } => {
            types::FormInputKind::Number(types::NumberInput { min, max, step, value })
        }
        FormInputKind::Choice { options, selected } => {
            let options = options.into_iter().map(|FormOption { id, label }| types::Choice { id, label }).collect();
            types::FormInputKind::Choice(types::ChoiceInput { options, selected })
        }
        FormInputKind::Text { value, longest } => {
            types::FormInputKind::Text(types::TextInput { value, longest: longest as u32 })
        }
    };
    let note = input.note.clone().map(|FormNote { when, words, heading, line }| types::FormNote {
        when: applies_out(when),
        words,
        heading,
        line,
    });
    types::FormInput { key: input.key.clone(), label: input.label.clone(), doc: input.doc.clone(), kind, note }
}

fn form_button(button: &FormButton) -> types::FormButton {
    let FormButton { id, label, primary, tooltip, kind, color, state, ends_row, opens, copies } = button.clone();
    types::FormButton {
        id,
        label,
        primary,
        tooltip,
        kind: match kind {
            FormButtonKind::Press => types::FormButtonKind::Press,
            FormButtonKind::Pick { picked } => types::FormButtonKind::Pick(picked),
            FormButtonKind::Label => types::FormButtonKind::Label,
            FormButtonKind::Note => types::FormButtonKind::Note,
        },
        color: color.map(color_out),
        state: form_button_state_out(state),
        ends_row,
        opens: opens.map(link_out),
        copies,
    }
}

pub(super) fn form(form: &Form) -> types::Form {
    let Form { id, title, body, untipped, inputs, heads, corner, buttons, columns, foot, main, exit } = form;
    let lines = |lines: &[FormLine]| lines.iter().map(form_line).collect();
    types::Form {
        id: id.clone(),
        title: title.clone(),
        body: lines(body),
        untipped: lines(untipped),
        inputs: inputs.iter().map(form_input).collect(),
        heads: heads.iter().map(|(key, line)| (key.clone(), form_line(line))).collect(),
        corner: corner.as_ref().map(form_button),
        buttons: buttons.iter().map(form_button).collect(),
        columns: *columns,
        foot: lines(foot),
        main: main.as_ref().map(form_button),
        exit: exit.as_ref().map(form_button),
    }
}

/// Values as a home keeps them, in words: what the schema makes of them is
/// the game's to know.
pub(super) fn kept_settings(settings: &StartSettings) -> types::StartSettings {
    let value = |given: &Given| match given {
        Given::Value(value) => value.to_string(),
        Given::Words(words) => words.clone(),
    };
    types::StartSettings {
        preset: settings.preset.clone(),
        version: settings.version,
        overrides: settings.overrides.iter().map(|(key, given)| (key.clone(), value(given))).collect(),
        session: session_out(settings.session),
        mode: settings.mode.clone(),
    }
}

pub(super) fn own_mode_ask(ask: OwnModeAsk) -> types::OwnModeAsk {
    use types::OwnModeAsk as There;
    match ask {
        OwnModeAsk::Save { name, settings } => {
            There::Save(types::ModeSave { name, settings: kept_settings(&settings) })
        }
        OwnModeAsk::Update { code, settings } => {
            There::Update(types::ModeUpdate { code, settings: kept_settings(&settings) })
        }
        OwnModeAsk::Rename { code, name } => There::Rename(types::ModeRename { code, name }),
        OwnModeAsk::Delete { code } => There::Delete(code),
        OwnModeAsk::Take { code } => There::Take(code),
    }
}

// --- From the room -------------------------------------------------------------

pub(super) fn hurt(hurt: types::Hurt) -> Hurt {
    match hurt {
        types::Hurt::Refused => Hurt::Refused,
        types::Hurt::Hurt => Hurt::Hurt,
        types::Hurt::Died(killer) => Hurt::Died { killer: killer.map(PlayerId::from_raw) },
    }
}

pub(super) fn given_settings(settings: types::StartSettings) -> StartSettings {
    StartSettings {
        preset: settings.preset,
        version: settings.version,
        overrides: settings.overrides.into_iter().map(|(key, words)| (key, Given::Words(words))).collect(),
        session: session(settings.session),
        mode: settings.mode,
    }
}

pub(super) fn own_modes(modes: types::OwnModes) -> OwnModes {
    let mode = |types::OwnMode { code, shown_code, name, settings }| OwnMode {
        code,
        shown_code,
        name,
        settings: given_settings(settings),
    };
    OwnModes {
        modes: modes.modes.into_iter().map(mode).collect(),
        most: modes.most as usize,
        longest_name: modes.longest_name as usize,
    }
}

pub(super) fn own_mode_answer(answer: types::OwnModeAnswer) -> OwnModeAnswer {
    OwnModeAnswer { done: answer.done, words: text(answer.words), plays: answer.plays }
}

pub(super) fn entry(entry: types::Entry) -> Entry {
    let options = entry.options.into_iter().map(|(word, name)| (word, text(name))).collect();
    Entry { options, selected: entry.selected }
}

pub(super) fn game_title(game: types::GameTitle) -> GameTitle {
    GameTitle { id: game.id, title: per_lang(game.title) }
}

pub(super) fn event(event: types::Event, names: &mut Outside) -> RoomEvent {
    let id = PlayerId::from_raw;
    let at = |at: types::BlockPos| BlockPos::new(at.x, at.y, at.z);
    let block = |event: types::BlockEvent, names: &Outside| BlockEvent {
        player: id(event.player),
        pos: at(event.pos),
        block: names.block_named(event.block),
    };
    match event {
        types::Event::Join(player) => RoomEvent::Join(id(player)),
        types::Event::Leave(player) => RoomEvent::Leave(id(player)),
        types::Event::Chat(chat) => RoomEvent::Chat(ChatEvent { player: id(chat.player), text: chat.text }),
        types::Event::BlockBreak(event) => RoomEvent::BlockBreak(block(event, names)),
        types::Event::BlockPlace(event) => RoomEvent::BlockPlace(block(event, names)),
        types::Event::UseItem(event) => RoomEvent::UseItem(UseItemEvent {
            player: id(event.player),
            item: Item::new(event.item.id, event.item.count).can_break(names.blocks_named(event.item.can_break)),
            target: event.block.map_or(UseTarget::Air, |block| UseTarget::Block(at(block))),
        }),
        types::Event::FellIntoVoid(player) => RoomEvent::FellIntoVoid(id(player)),
        types::Event::Command(event) => {
            RoomEvent::Command(CommandEvent { player: id(event.player), name: event.name, args: event.args })
        }
        types::Event::MenuChoice(choice) => {
            RoomEvent::MenuChoice(MenuChoice { player: id(choice.player), menu: choice.menu, choice: choice.choice })
        }
        types::Event::ScreenClick(click) => RoomEvent::ScreenClick(ScreenClick {
            player: id(click.player),
            screen: click.screen,
            element: click.element,
            pick: match click.pick {
                types::Pick::Press => Pick::Press,
                types::Pick::Option(index) => Pick::Option(index as usize),
                types::Pick::Number(number) => Pick::Number(number),
                types::Pick::Member(member) => Pick::Member { index: member.index as usize, on: member.on },
                types::Pick::Text(text) => Pick::Text(text),
            },
        }),
        types::Event::Form(answer) => {
            let value = |value| match value {
                types::FormValue::Toggle(on) => FormValue::Toggle(on),
                types::FormValue::Number(number) => FormValue::Number(number),
                types::FormValue::Choice(id) => FormValue::Choice(id),
                types::FormValue::Text(text) => FormValue::Text(text),
            };
            RoomEvent::Form(FormAnswer {
                player: id(answer.player),
                form: answer.form,
                action: match answer.action {
                    types::FormAction::Button(id) => FormAction::Button(id),
                    types::FormAction::Edit => FormAction::Edit,
                    types::FormAction::Closed => FormAction::Closed,
                },
                values: answer.values.into_iter().map(|(key, given)| (key, value(given))).collect(),
            })
        }
        types::Event::OpenRoomMenu(player) => RoomEvent::OpenRoomMenu(id(player)),
        types::Event::Attack(attack) => RoomEvent::Attack(AttackEvent {
            attacker: id(attack.attacker),
            victim: id(attack.victim),
            damage: attack.damage,
        }),
        types::Event::Damage(hit) => RoomEvent::Damage(Hit {
            player: id(hit.player),
            cause: damage_cause(hit.cause),
            amount: hit.amount,
            attacker: hit.attacker.map(id),
        }),
        types::Event::Death(death) => {
            RoomEvent::Death(DeathEvent { player: id(death.player), killer: death.killer.map(id) })
        }
    }
}
