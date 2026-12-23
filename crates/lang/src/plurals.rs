//! The plural forms a count takes: CLDR's cardinal rules, in CLDR's own
//! words.
//!
//! A language's rules are copied from CLDR as they stand there
//! (`common/supplemental/plurals.xml`) and read when the program starts, not
//! written again in Rust: a game built into a `.kermis` file is told the rules
//! of languages it never heard of, and nobody has to turn a rule into code,
//! which is where the mistakes are made. The syntax is that of UTS #35,
//! part 3, "Plural rules syntax".
//!
//! Only whole numbers have a rule here: every other count is *other*. Of
//! CLDR's operands `n` and `i` are then the number, and the rest, which speak
//! of digits after the point and of compact notation, are 0.

/// The plural forms a key may be written in, after `#`: every category CLDR
/// has, since a file may be in any language, whatever the room speaks.
pub const PLURAL_FORMS: [&str; 6] = ["zero", "one", "two", "few", "many", "other"];

/// The form of whatever no rule takes.
pub(crate) const OTHER: &str = "other";

/// A language's rules: the first that holds names the form.
#[derive(Debug, Clone, Default)]
pub(crate) struct Plurals(Vec<(&'static str, Rule)>);

impl Plurals {
    /// Rules by the form each gives. One that does not read never holds, as
    /// its counts are *other* then: a game must still open where the rules
    /// have come to say more than it can read.
    pub fn new(rules: &[(&str, &str)]) -> Self {
        let known = |form: &str| PLURAL_FORMS.into_iter().find(|known| *known == form);
        Self(rules.iter().filter_map(|(form, rule)| Some((known(form)?, Rule::read(rule)?))).collect())
    }

    /// The form of a whole number, whatever its sign.
    pub fn form(&self, count: u64) -> &'static str {
        self.0.iter().find(|(_, rule)| rule.holds(count)).map_or(OTHER, |(form, _)| form)
    }

    /// Every form a count can take, *other* included.
    pub fn forms(&self) -> impl Iterator<Item = &'static str> {
        self.0.iter().map(|(form, _)| *form).chain([OTHER])
    }
}

/// Relations joined by *and*, in groups joined by *or*.
#[derive(Debug, Clone)]
struct Rule(Vec<Vec<Relation>>);

/// `i % 10 = 2..4,9`, or with `!=`.
#[derive(Debug, Clone)]
struct Relation {
    /// The operand is the number itself; any other is 0.
    number: bool,
    modulus: Option<u64>,
    equal: bool,
    ranges: Vec<(u64, u64)>,
}

impl Rule {
    fn read(rule: &str) -> Option<Rule> {
        let all = |group: &str| group.split(" and ").map(Relation::read).collect();
        rule.split(" or ").map(all).collect::<Option<Vec<_>>>().map(Rule)
    }

    fn holds(&self, count: u64) -> bool {
        self.0.iter().any(|group| group.iter().all(|relation| relation.holds(count)))
    }
}

impl Relation {
    fn read(relation: &str) -> Option<Relation> {
        let (left, right) = relation.split_once('=')?;
        let (left, equal) = left.strip_suffix('!').map_or((left, true), |left| (left, false));
        let (operand, modulus) = match left.split_once('%') {
            Some((operand, modulus)) => (operand, Some(modulus.trim().parse().ok().filter(|by| *by > 0)?)),
            None => (left, None),
        };
        let number = match operand.trim() {
            "n" | "i" => true,
            "v" | "w" | "f" | "t" | "c" | "e" => false,
            _ => return None,
        };
        let range = |range: &str| {
            let (first, last) = range.split_once("..").unwrap_or((range, range));
            Some((first.trim().parse().ok()?, last.trim().parse().ok()?))
        };
        let ranges = right.split(',').map(range).collect::<Option<_>>()?;
        Some(Relation { number, modulus, equal, ranges })
    }

    fn holds(&self, count: u64) -> bool {
        let value = if self.number { count } else { 0 };
        let value = self.modulus.map_or(value, |modulus| value % modulus);
        self.ranges.iter().any(|(first, last)| (first..=last).contains(&&value)) == self.equal
    }
}

#[cfg(test)]
#[path = "plurals_tests.rs"]
mod tests;
