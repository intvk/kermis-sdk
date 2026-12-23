//! What the two sides of `wit/game.wit` share: the enums that read the same
//! in the SDK and across the line, named once. Each side has types of its
//! own from the same WIT, so what turns one into the other is made twice,
//! by this macro: here for a game built as a component (`guest.rs`), and in
//! the room's half (`crates/guest`).

/// For each enum `name(there) -> here` and `name_out(here) -> there`, with
/// `there` in the module `$types`. A variant one side lacks does not build.
#[doc(hidden)]
#[macro_export]
macro_rules! __same_enums {
    ($types:ident) => {
        $crate::__same_enums! { $types:
            color, color_out: Color {
                Black, DarkBlue, DarkGreen, DarkAqua, DarkRed, DarkPurple, Gold, Gray, DarkGray, Blue, Green, Aqua,
                Red, LightPurple, Yellow, White
            }
            mark, mark_out: Mark { Asks, Done, No, Warning, Info }
            icon, icon_out: Icon { Clock, Heart, Star, Coin, EmptyHeart, Crown }
            banner, banner_out: Banner { Versus }
            hud_height, hud_height_out: HudHeight { ActionBar, Hearts, Hotbar }
            notice_sign, notice_sign_out: NoticeSign { Plus, Minus }
            bossbar_color, bossbar_color_out: BossbarColor { Pink, Blue, Red, Green, Yellow, Purple, White }
            bossbar_style, bossbar_style_out: BossbarStyle { Solid, Notched6, Notched10, Notched12, Notched20 }
            particle, particle_out: Particle { HappyVillager, SweepAttack }
            countdown_style, countdown_style_out: CountdownStyle { Plain, Slide, Flip, Punch }
            respawn, respawn_out: Respawn { AtSpawn, Spectator }
            game_mode, game_mode_out: GameMode { Adventure, Survival, Spectator }
            time, time_out: Time { Day, Night }
            weather, weather_out: Weather { Clear, Rain, Thunder }
            damage_cause, damage_cause_out: DamageCause { Attack, Fall, Void, Game }
            link, link_out: Link { Discord }
            tone, tone_out: Tone { Plain, Muted, Success, Warning, Failure }
            applies, applies_out: Applies { Now, NextRound, NextGame }
            form_button_state, form_button_state_out: FormButtonState { Ready, Off, Absent }
            session, session_out: Session { Private, Public }
        }
    };
    ($types:ident: $($read:ident, $write:ident: $name:ident { $($variant:ident),* })*) => {$(
        // Each side needs only one way of most.
        #[allow(dead_code)]
        pub(crate) fn $read(there: $types::$name) -> $crate::$name {
            match there {
                $( $types::$name::$variant => $crate::$name::$variant, )*
            }
        }

        #[allow(dead_code)]
        pub(crate) fn $write(here: $crate::$name) -> $types::$name {
            match here {
                $( $crate::$name::$variant => $types::$name::$variant, )*
            }
        }
    )*};
}
