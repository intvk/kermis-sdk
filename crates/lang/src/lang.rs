//! [`Lang`], the languages the room speaks, and [`PerLang`], one value for
//! each of them.
//!
//! The room renders every text for the player who reads it, in their
//! language. Which one a player gets is the host's to say (`Host::lang`),
//! from the language their client is set to; a game reads it with
//! `Room::lang`.
//!
//! Text the host only shows (`Room::broadcast`, a title, a menu)
//! is rendered by the SDK. Text a game measures to lay something out — a
//! HUD line with a panel as wide as its words, a screen — the game renders
//! itself (`Room::text`) and builds once per language, as a
//! [`PerLang`]: the host keeps every version, shows each player theirs,
//! and shows another one to a player who switches language.

use std::fmt;

use crate::languages::{Language, Spoken, spoken};

/// A language the room speaks. Every player reads one; a client set to
/// anything the room does not speak reads English.
///
/// Which there are is the room's to say ([`Lang::all`]), not the game's to
/// know: a game goes on being played after the room has learnt another.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Lang(u8);

// Named as the variants of an enum are: a language is one of a list, which is
// only not known when the code is compiled.
#[allow(non_upper_case_globals)]
impl Lang {
    /// English: what every text is written in first, and what a text
    /// missing in another language falls back to.
    pub const En: Lang = Lang(0);

    /// Russian, for tests of what the network says in it. Nothing else has a
    /// reason to name a language.
    #[cfg(any(test, feature = "testing"))]
    pub const Ru: Lang = Lang(1);
}

impl Lang {
    /// Every language, in order: English first.
    pub fn all() -> impl DoubleEndedIterator<Item = Lang> + ExactSizeIterator + Clone {
        // `speak` lets no more of them in than a `u8` numbers.
        (0..spoken().len()).map(|index| Lang(index as u8))
    }

    /// The language for a client's locale, as Client Information carries
    /// it (`"en_us"`, `"ru_ru"`): English for one that is no language's.
    pub fn from_locale(locale: &str) -> Lang {
        let reads = |lang: &Lang| lang.language().locales.iter().any(|known| locale.eq_ignore_ascii_case(known));
        Lang::all().find(reads).unwrap_or_default()
    }

    /// The language of a code, if the room speaks it.
    pub fn of_code(code: &str) -> Option<Lang> {
        Lang::all().find(|lang| lang.code() == code)
    }

    /// The language's code, as its string file is named: `"en"`, `"ru"`.
    pub fn code(self) -> &'static str {
        self.language().code
    }

    /// All there is to say of it: what a component is told.
    #[doc(hidden)]
    pub fn language(self) -> &'static Language {
        &self.spoken().language
    }

    /// Its place among [`Lang::all`], which is what crosses the boundary to a
    /// component.
    #[doc(hidden)]
    pub fn index(self) -> usize {
        usize::from(self.0)
    }

    /// The language in a place, if there is one.
    #[doc(hidden)]
    pub fn at(index: usize) -> Option<Lang> {
        Lang::all().nth(index)
    }

    pub(crate) fn spoken(self) -> &'static Spoken {
        &spoken()[self.index()]
    }
}

impl fmt::Debug for Lang {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.code())
    }
}

/// Every language the client can be set to, by the name of its file: `en_us`
/// from the 26.4.1 jar, the rest from the 26.4 asset index
/// (`minecraft/lang/*.json`). For a line of the client's own that the server
/// pack changes: the client reads `en_us` and then the chosen language over
/// it, so the line goes in every one of their files; a language the client
/// gains later shows its own.
pub const CLIENT_LANGUAGES: [&str; 145] = [
    "en_us", "af_za", "ar_sa", "ast_es", "az_az", "ba_ru", "bar", "be_by", "be_latn", "bg_bg", "br_fr", "brb", "bs_ba",
    "ca_es", "cbk_zam", "cs_cz", "cv_cu", "cy_gb", "da_dk", "de_at", "de_ch", "de_de", "el_gr", "en_au", "en_ca",
    "en_gb", "en_nz", "en_pt", "en_ud", "enp", "enws", "eo_uy", "es_ar", "es_cl", "es_ec", "es_es", "es_mx", "es_uy",
    "es_ve", "esan", "et_ee", "eu_es", "fa_ir", "fi_fi", "fil_ph", "fo_fo", "fr_ca", "fr_ch", "fr_fr", "fra_de",
    "fur_it", "fy_nl", "ga_ie", "gd_gb", "gl_es", "go_fr", "got_de", "hal_ua", "haw_us", "he_il", "hi_in", "hn_no",
    "hr_hr", "hu_hu", "hy_am", "id_id", "ig_ng", "io_en", "is_is", "isv", "it_it", "ja_jp", "jbo_en", "jv_id", "ka_ge",
    "kk_kz", "kn_in", "ko_kr", "ksh", "kw_gb", "ky_kg", "la_la", "lb_lu", "li_li", "lmo", "lo_la", "lol_us", "lt_lt",
    "lv_lv", "lzh", "mk_mk", "mn_mn", "ms_my", "mt_mt", "nah", "nds_de", "nl_be", "nl_nl", "nn_no", "no_no", "oc_fr",
    "ovd", "pl_pl", "pls", "pt_br", "pt_pt", "qcb_es", "qid", "qya_aa", "ro_ro", "rpr", "ru_ru", "ry_ua", "sah_sah",
    "se_no", "sk_sk", "sl_si", "so_so", "sq_al", "sr_cs", "sr_sp", "sv_se", "sxu", "szl", "ta_in", "th_th", "tl_ph",
    "tlh_aa", "tok", "tr_tr", "tt_ru", "tzo_mx", "uk_ua", "uz_uz", "val_es", "vec_it", "vi_vn", "vp_vl", "vro",
    "yi_de", "yo_ng", "zh_cn", "zh_hk", "zh_tw", "zlm_arab",
];

/// One value for each [`Lang`]: a HUD line, a sidebar, a screen, built once
/// per language.
///
/// ```
/// # use kermis_lang::{Lang, PerLang};
/// let codes = PerLang::new(|lang| lang.code());
/// assert_eq!(*codes.get(Lang::En), "en");
/// ```
///
/// Something with no words in it — names, numbers, pictures — is the same
/// in every language: a value converts into a `PerLang` of copies of it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PerLang<T>(Vec<T>);

impl<T> PerLang<T> {
    /// A value per language, made by `make` for each, English first.
    pub fn new(make: impl FnMut(Lang) -> T) -> Self {
        Self(Lang::all().map(make).collect())
    }

    /// The values of every language, in order; `None` if there are more or
    /// fewer of them than languages.
    #[doc(hidden)]
    pub fn from_list(versions: Vec<T>) -> Option<Self> {
        (versions.len() == Lang::all().len()).then_some(Self(versions))
    }

    /// The value for one language.
    pub fn get(&self, lang: Lang) -> &T {
        &self.0[lang.index()]
    }

    /// The value for one language, to change.
    pub fn get_mut(&mut self, lang: Lang) -> &mut T {
        &mut self.0[lang.index()]
    }

    /// Each language with its value, English first.
    pub fn iter(&self) -> impl Iterator<Item = (Lang, &T)> {
        Lang::all().zip(&self.0)
    }

    /// Each value made into another, language by language.
    pub fn map<U>(&self, mut f: impl FnMut(Lang, &T) -> U) -> PerLang<U> {
        PerLang::new(|lang| f(lang, self.get(lang)))
    }
}

impl<T: PartialEq> PerLang<T> {
    /// Whether the value is one and the same in every language.
    pub fn is_same(&self) -> bool {
        self.0.iter().all(|version| *version == self.0[0])
    }
}

impl<T: Clone> PerLang<T> {
    /// The same value in every language.
    pub fn same(value: T) -> Self {
        Self(vec![value; Lang::all().len()])
    }
}

impl<T: Clone> From<T> for PerLang<T> {
    fn from(value: T) -> Self {
        Self::same(value)
    }
}

impl<T: Clone> From<&T> for PerLang<T> {
    fn from(value: &T) -> Self {
        Self::same(value.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_ru_ru_is_russian() {
        assert_eq!(Lang::from_locale("ru_ru"), Lang::Ru);
        assert_eq!(Lang::from_locale("RU_RU"), Lang::Ru);
        for other in ["en_us", "uk_ua", "be_by", "kk_kz", "ru", "", "ru_ru "] {
            assert_eq!(Lang::from_locale(other), Lang::En, "{other:?}");
        }
    }

    #[test]
    fn a_value_per_language_keeps_its_order() {
        let codes = PerLang::new(Lang::code);
        assert_eq!(*codes.get(Lang::En), "en");
        assert_eq!(*codes.get(Lang::Ru), "ru");
        let order: Vec<_> = codes.iter().map(|(lang, code)| (lang, *code)).collect();
        assert_eq!(order[..2], [(Lang::En, "en"), (Lang::Ru, "ru")]);
        assert_eq!(order, Lang::all().map(|lang| (lang, lang.code())).collect::<Vec<_>>());
        assert_eq!(PerLang::from(7), PerLang::new(|_| 7));
        assert!(PerLang::from(7).is_same() && !codes.is_same());
        assert_eq!(PerLang::from_list(Lang::all().map(Lang::code).collect()), Some(codes));
        assert_eq!(PerLang::from_list(vec!["en"]), None);
        assert_eq!(PerLang::from_list(Lang::all().map(Lang::code).chain(["xx"]).collect()), None);
    }
}
