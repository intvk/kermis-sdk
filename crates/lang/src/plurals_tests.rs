use super::*;
use crate::languages::NETWORK;

/// CLDR 48's file, whole, with its licence beside it.
const CLDR: &str = include_str!("../tests/cldr/plurals.xml");

/// A `<pluralRules>` of CLDR's: its languages, and each form with its rule
/// and the whole numbers CLDR lists for it.
struct Set {
    locales: Vec<&'static str>,
    forms: Vec<(&'static str, &'static str, Vec<u64>)>,
}

/// What stands between two marks, and what follows.
fn between(text: &'static str, open: &str, close: &str) -> Option<(&'static str, &'static str)> {
    text.split_once(open)?.1.split_once(close)
}

/// The numbers of `@integer 0, 2~16, 100, 1c6, …`. Those with a `c` are of
/// compact notation ("1 million"), which no count here is written in.
fn samples(listed: &str) -> Vec<u64> {
    let listed = listed.split_once("@integer").map_or("", |(_, listed)| listed);
    let listed = listed.split('@').next().unwrap_or_default().split(',').map(str::trim);
    let number = |text: &str| text.parse::<u64>().unwrap_or_else(|error| panic!("{text:?}: {error}"));
    listed
        .filter(|one| !one.is_empty() && *one != "…" && !one.contains('c'))
        .flat_map(|one| match one.split_once('~') {
            Some((first, last)) => number(first)..=number(last),
            None => number(one)..=number(one),
        })
        .collect()
}

fn cldr() -> Vec<Set> {
    let mut sets = Vec::new();
    let mut rest = CLDR;
    while let Some((set, after)) = between(rest, "<pluralRules ", "</pluralRules>") {
        rest = after;
        let (locales, mut rules) = between(set, "locales=\"", "\"").expect("its languages");
        let mut forms = Vec::new();
        while let Some((form, after)) = between(rules, "count=\"", "\">") {
            let (rule, after) = after.split_once("</pluralRule>").expect("an end");
            rules = after;
            forms.push((form, rule.split('@').next().unwrap_or_default().trim(), samples(rule)));
        }
        sets.push(Set { locales: locales.split(' ').collect(), forms });
    }
    sets
}

fn rules(set: &Set) -> Vec<(&'static str, &'static str)> {
    set.forms.iter().filter(|(form, ..)| *form != OTHER).map(|(form, rule, _)| (*form, *rule)).collect()
}

/// Every rule CLDR has is read, and gives each number CLDR lists the form
/// CLDR lists it under: so whatever language comes to the table, its rule
/// works, in a game built today as well.
#[test]
fn every_rule_of_cldr_gives_cldrs_own_samples_their_form() {
    let (mut sets, mut numbers) = (0, 0);
    for set in cldr() {
        let given = rules(&set);
        let plurals = Plurals::new(&given);
        assert_eq!(plurals.0.len(), given.len(), "a rule of {:?} is not read", set.locales);
        for (form, _, samples) in &set.forms {
            for &number in samples {
                assert_eq!(plurals.form(number), *form, "{number} in {:?}", set.locales);
                numbers += 1;
            }
        }
        sets += 1;
    }
    // What the file holds, counted by grep: a reader that finds nothing
    // would agree with everything.
    assert_eq!(sets, CLDR.matches("<pluralRules ").count());
    assert!(sets > 30 && numbers > 1000, "{sets} sets, {numbers} numbers");
}

/// The rules of the network's languages are CLDR's, letter by letter.
#[test]
fn the_networks_rules_are_cldrs() {
    let sets = cldr();
    for language in NETWORK {
        let code = language.code;
        let set = sets.iter().find(|set| set.locales.contains(&code));
        assert_eq!(rules(set.unwrap_or_else(|| panic!("CLDR has no {code}"))), language.plurals, "{code}");
    }
}

#[test]
fn a_rule_nobody_can_read_never_holds() {
    for rule in ["", "x = 1", "n % 0 = 1", "n = ", "n is 1", "n = one", "n = 1 and"] {
        assert_eq!(Plurals::new(&[("one", rule)]).form(1), OTHER, "{rule:?}");
    }
    assert_eq!(Plurals::new(&[("dual", "n = 1")]).form(1), OTHER);
}
