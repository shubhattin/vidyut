/*!
Root nouns: stems that end in a dhatu with an empty krt-pratyaya such as `kvip`.

A root noun is still a dhatu (*kvibantā dhātutvaṃ na jahati*), and this is why it declines
differently from other stems with the same final sound: `rAjaSrI` has `rAjaSriyO` (6.4.77), and
`ASis` has `ASIH` (8.2.76).

If such a stem is derived with `kvip`, its dhatu is a term of its own. But if it is given as a basic
pratipadika, the whole stem is one term. The functions here recognize the common ones by their
endings (see [`dhatu_ending`]) and work for both cases.
*/

use crate::args::{BasicPratipadika, Upasarga};
use crate::core::Rule::Varttika;
use crate::core::{Prakriya, PrakriyaTag as PT, Rule, Term};
use crate::sounds::{s, Set};

const HAL: Set = s(&["hal"]);

/// Endings of basic pratipadikas that are root nouns, with the dhatu they end in.
///
/// `BU`, `SrI`, etc. end hardly any other stems. The other endings are restricted to the words that
/// are in use, so that they don't match a stem that ends in some other suffix.
const DHATU_ENDINGS: &[(&str, &str)] = &[
    ("SrI", "SrI"),
    ("hrI", "hrI"),
    ("krI", "krI"),
    ("prU", "prU"),
    ("BU", "BU"),
    ("DI", "DI"),
    ("apaBI", "BI"),
    ("gataBI", "BI"),
    ("vItaBI", "BI"),
    ("petaBI", "BI"),
    ("nirBI", "BI"),
    ("senAnI", "nI"),
    ("grAmaRI", "RI"),
    ("agraRI", "RI"),
    ("unnI", "nI"),
    ("KalapU", "pU"),
    ("malapU", "pU"),
    ("prasU", "sU"),
    ("vIrasU", "sU"),
    ("putrasU", "sU"),
    ("brahmasU", "sU"),
    // `ASis` and its compounds, `praSis`, ...
    ("Sis", "Sis"),
    ("sajuz", "juz"),
];

/// Root nouns that are too short to recognize by their ending.
const DHATU_STEMS: &[(&str, &str)] = &[
    ("BI", "BI"),
    ("viBI", "BI"),
    ("aBI", "BI"),
    ("nI", "nI"),
    ("pU", "pU"),
    ("lU", "lU"),
    ("jU", "jU"),
    ("DU", "DU"),
];

/// Stems with the same ending as a root noun: `ozaDI` ends in `NI`, and `dfmBU` in an unadi `U`.
const NOT_DHATU_ENDINGS: &[&str] = &["ozaDI", "OzaDI", "dfmBU"];

/// Endings of root nouns in `BU` that take `yaR` and not `uvaN` (6.4.84 and its varttika).
const BHU_WITH_YAN: &[&str] = &["varzABU", "dfnBU", "karaBU", "kAraBU", "punarBU"];

/// The dhatu that ends the basic pratipadika `text`, if `text` is a root noun.
fn dhatu_ending(text: &str) -> Option<&'static str> {
    if NOT_DHATU_ENDINGS.iter().any(|x| text.ends_with(x)) {
        return None;
    }
    let by_stem = DHATU_STEMS.iter().find(|(stem, _)| text == *stem);
    let by_ending = || DHATU_ENDINGS.iter().find(|(end, _)| text.ends_with(end));
    by_stem.or_else(by_ending).map(|(_, dhatu)| *dhatu)
}

/// Returns whether `basic` is a root noun, such as `rAjaSrI` or `ASis`.
pub(crate) fn is_root_noun(basic: &BasicPratipadika) -> bool {
    !basic.is_nyap && !basic.is_avyaya && dhatu_ending(basic.text()).is_some()
}

/// A root noun that ends in `I` or `U`, split into its dhatu and what comes before it.
struct RootNoun<'a> {
    dhatu: &'a str,
    /// The text of the first member in a basic pratipadika.
    text_before: &'a str,
    /// The term before the dhatu.
    term_before: Option<&'a Term>,
}

fn split(p: &Prakriya, i: usize) -> Option<RootNoun<'_>> {
    let t = p.get_if(i, |t| t.is_dhatu())?;
    let text = t.text.as_str();
    let dhatu = if t.is_basic_pratipadika() {
        dhatu_ending(text)?
    } else {
        text
    };
    Some(RootNoun {
        dhatu,
        text_before: &text[..text.len() - dhatu.len()],
        term_before: p.prev_not_empty(i).and_then(|i| p.get(i)),
    })
}

impl RootNoun<'_> {
    fn has_purva(&self) -> bool {
        !self.text_before.is_empty() || self.term_before.is_some()
    }

    /// The text of the member before the dhatu.
    fn purva(&self) -> &str {
        match self.term_before {
            Some(t) if self.text_before.is_empty() => &t.text,
            _ => self.text_before,
        }
    }

    fn is_after_gati(&self) -> bool {
        // `nir` and `dur` as the first member of a bahuvrihi (`nirBI`, `durDI`) are not gatis of
        // the dhatu (Siddhantakaumudi on 6.4.82, for `durDiyaH`).
        self.term_before.is_some_and(|t| t.is_upasarga())
            || (!matches!(self.purva(), "nir" | "dur") && self.purva().parse::<Upasarga>().is_ok())
    }

    fn is_samyogapurva(&self) -> bool {
        self.dhatu.chars().filter(|c| HAL.contains(*c)).count() >= 2
    }
}

/// Returns whether the basic pratipadika at `i` ends in a dhatu whose final vowel follows a samyoga
/// (`rAjaSrI`, but not `unnI`), or `None` if the term is something else.
pub(crate) fn is_samyogapurva(p: &Prakriya, i: usize) -> Option<bool> {
    p.get_if(i, |t| t.is_basic_pratipadika())?;
    Some(split(p, i)?.is_samyogapurva())
}

/// Returns whether the term at `i` is `suDI`, which 6.4.85 excludes from 6.4.82.
pub(crate) fn is_sudhi(p: &Prakriya, i: usize) -> bool {
    p.has(i, |t| t.has_text("suDI"))
        || split(p, i).is_some_and(|x| x.dhatu == "DI" && x.purva() == "su")
}

/// Returns whether the term at `i` is a basic pratipadika that ends in the dhatu `nI`.
pub(crate) fn is_basic_ni(p: &Prakriya, i: usize) -> bool {
    p.has(i, |t| t.is_basic_pratipadika())
        && split(p, i).is_some_and(|x| matches!(x.dhatu, "nI" | "RI"))
}

/// Returns whether the term at `i` ends in the dhatu `BU` as a root noun.
pub(crate) fn is_bhu(p: &Prakriya, i: usize) -> bool {
    p.has(i, |t| t.has_text("BU")) || split(p, i).is_some_and(|x| x.dhatu == "BU")
}

/// Returns the rule that gives `yaR` to the term at `i` if it is a root noun in `BU` that takes it:
/// `punarBvO`, `varzABvO`, ...
pub(crate) fn bhu_yan_rule(p: &Prakriya, i: usize) -> Option<Rule> {
    let t = p.get(i)?;
    let word = if t.is_basic_pratipadika() {
        BHU_WITH_YAN.iter().find(|x| t.ends_with(x))
    } else if t.has_text("BU") {
        let prev = p.get(p.prev_not_empty(i)?)?;
        BHU_WITH_YAN
            .iter()
            .find(|x| x.strip_suffix("BU") == Some(prev.text.as_str()))
    } else {
        None
    }?;
    Some(if *word == "varzABU" {
        "6.4.84".into()
    } else {
        Varttika("6.4.84.1")
    })
}

/// Returns whether the root noun at `i` follows a word that is neither its gati nor its karaka.
///
/// Such a word blocks 6.4.82 and 6.4.83 (*gatikārakapūrvasyaiveṣyate*): `SudDaDiyO`, but `praDyO`
/// and `grAmaRyO`.
pub(crate) fn has_purva_other_than_gati_or_karaka(p: &Prakriya, i: usize) -> bool {
    let Some(x) = split(p, i) else {
        return false;
    };
    if !x.has_purva() || x.is_after_gati() {
        false
    } else if x.text_before.is_empty() {
        // The first member of these samasas is a viseshana, not a karaka. The first member of an
        // upapada-samasa is a karaka.
        p.has_tag_in(&[PT::Karmadharaya, PT::Bahuvrihi])
    } else {
        // `SudDaDI`, `gataBI`, ... are bahuvrihis. But `KalapU`, `senAnI`, ... have a karaka.
        matches!(x.dhatu, "DI" | "BI")
    }
}

/// Returns whether the final `I` or `U` of the term at `i` becomes `iy` or `uv` before a vowel, so
/// that the stem is not `nadI` by 1.4.4 (*neyaṅuvaṅsthānāv astrī*).
pub(crate) fn is_iyan_uvan_sthana(p: &Prakriya, i: usize) -> bool {
    // iyan-uvan are defined in 6.4.77 (Snu-dhAtu-bhruvAm) -- only dhAtu and bhrU apply here.
    if p.has(i, |t| t.ends_with("BrU")) {
        return true;
    }
    if p.has(i, |t| t.has_text("strI")) {
        return false;
    }
    let Some(x) = split(p, i) else {
        return p.has(i, |t| t.is_dhatu());
    };
    let has_yan = x.has_purva()
        && !x.is_samyogapurva()
        && !has_purva_other_than_gati_or_karaka(p, i)
        && !is_sudhi(p, i)
        && (x.dhatu != "BU" || bhu_yan_rule(p, i).is_some());
    !has_yan
}

/// Returns whether the root noun at `i` is not feminine by nature (*nityastrī*), so that it is never
/// `nadI`: `svayamBuve` and `grAmaRye`, but `BuvE` and `punarBvE`.
pub(crate) fn is_agent_noun(p: &Prakriya, i: usize) -> bool {
    split(p, i).is_some_and(|x| {
        x.has_purva()
            && (matches!(x.dhatu, "nI" | "RI" | "pU" | "sU")
                || (x.dhatu == "BU" && bhu_yan_rule(p, i).is_none()))
    })
}

#[cfg(test)]
mod tests {
    use super::dhatu_ending;

    #[test]
    fn finds_the_dhatu_of_a_root_noun() {
        for (text, dhatu) in [
            ("SrI", "SrI"),
            ("rAjaSrI", "SrI"),
            ("suDI", "DI"),
            ("sadDI", "DI"),
            ("svayamBU", "BU"),
            ("yavakrI", "krI"),
            ("kawaprU", "prU"),
            ("senAnI", "nI"),
            ("grAmaRI", "RI"),
            ("nirBI", "BI"),
            ("ASis", "Sis"),
            ("nI", "nI"),
            ("sajuz", "juz"),
        ] {
            assert_eq!(dhatu_ending(text), Some(dhatu), "{text}");
        }
        for text in [
            "nadI", "yAminI", "lakzmI", "vaDU", "camU", "ozaDI", "mahOzaDI", "havis", "karaBI",
        ] {
            assert_eq!(dhatu_ending(text), None, "{text}");
        }
    }
}
