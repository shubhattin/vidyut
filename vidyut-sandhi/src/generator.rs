/*!
Utilities for generating sandhi rules.

For details, see the `create_rules` function below.
*/
use rustc_hash::FxHashSet;
use std::sync::OnceLock;

use crate::sounds::Set;

/// All vowels.
const AC: &str = "aAiIuUfFxXeEoO";
/// All consonants.
const HAL: &str = "kKgGNcCjJYwWqQRtTdDnpPbBmyrlvSzsh";

/// Models a sandhi rule.
///
/// We model rules as having three parts: a first part, a second part, and the resulting
/// combination. For example, if the rule is `a + i --> e`, then:
///
/// - the first part is `a`
/// - the second part is `i`
/// - the result is `e`.
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct Rule {
    first: String,
    second: String,
    result: String,
}

impl Rule {
    /// Returns the first part of the rule.
    pub fn first(&self) -> &str {
        &self.first
    }
    /// Returns the second part of the rule.
    pub fn second(&self) -> &str {
        &self.second
    }
    /// Returns the result of the rule.
    pub fn result(&self) -> &str {
        &self.result
    }
}

trait Sandhi {
    /// Adds the given rule.
    fn add(&mut self, first: String, second: String, result: String);
}

impl Sandhi for Vec<Rule> {
    fn add(&mut self, first: String, second: String, result: String) {
        self.push(Rule {
            first,
            second,
            result,
        });
    }
}

/// Returns whether two vowels are *similar* and share the same point of pronunciation.
fn is_savarna_ac(f: char, s: char) -> bool {
    f.to_lowercase().to_string() == s.to_lowercase().to_string()
}

/// Returns whether the given sound is voiced.
fn is_ghoshavat(c: char) -> bool {
    static S: OnceLock<Set> = OnceLock::new();
    S.get_or_init(|| Set::from(r"aAiIuUfFxXeEoOgGNjJYqQRdDnbBmyrlvh"));
    S.get().unwrap().contains(c)
}

/// Returns whether the given sound is nasal.
fn is_anunasika(c: char) -> bool {
    static S: OnceLock<Set> = OnceLock::new();
    S.get_or_init(|| Set::from(r"NYRnm"));
    S.get().unwrap().contains(c)
}

/// Returns the lengthened form of a vowel.
fn to_dirgha(f: char) -> char {
    match f {
        'a' | 'A' => 'A',
        'i' | 'I' => 'I',
        'u' | 'U' => 'U',
        'f' | 'F' => 'F',
        'x' | 'X' => 'X',
        'e' => 'e',
        'E' => 'E',
        'o' => 'o',
        'O' => 'O',
        _ => panic!("Received non-vowel"),
    }
}

/// Converts a vowel to its semivowel.
fn to_yan(f: char) -> char {
    match f {
        'i' | 'I' => 'y',
        'u' | 'U' => 'v',
        'f' | 'F' => 'r',
        'x' | 'X' => 'l',
        _ => panic!("Received non-ik"),
    }
}

/// Sandhi for initial a/A.
fn a_sandhi(rules: &mut Vec<Rule>) {
    for f in "aA".chars() {
        for s in AC.chars() {
            let result = match s {
                'a' | 'A' => "A",
                'i' | 'I' => "e",
                'u' | 'U' => "o",
                'f' | 'F' => "ar",
                'x' | 'X' => "al",
                'e' => "E",
                'E' => "E",
                'o' => "O",
                'O' => "O",
                _ => panic!("Unknown ac"),
            };
            rules.add(f.to_string(), s.to_string(), result.to_string());
        }
    }
}

/// Sandhi for in initial i/I/u/U/f/F/x/X.
fn ik_sandhi(rules: &mut Vec<Rule>) {
    for f in "iIuUfF".chars() {
        for s in AC.chars() {
            let first = f.to_string();
            let second = s.to_string();
            let result = if is_savarna_ac(f, s) {
                to_dirgha(s).to_string()
            } else {
                to_yan(f).to_string() + " " + &s.to_string()
            };
            rules.add(first, second, result);
        }
    }
}

/// Sandhi for initial e/E/o/O.
fn ec_sandhi(rules: &mut Vec<Rule>) {
    // 6.1.78 changes the first vowel to ay, av, Ay, or Av, and 8.3.19 optionally drops the final
    // `y` or `v`. Before `a`, 6.1.109 applies to `e` and `o` instead.
    //
    // Use separate loops to keep rules nicely ordered.
    for (f, lopa, ayav) in [("e", "a", "ay"), ("o", "a", "av")] {
        for s in AC.chars() {
            if s == 'a' {
                rules.add(f.to_string(), s.to_string(), format!("{f} '"));
                // For texts that don't write the avagraha.
                rules.add(f.to_string(), s.to_string(), f.to_string());
            } else {
                rules.add(f.to_string(), s.to_string(), format!("{lopa} {s}"));
                rules.add(f.to_string(), s.to_string(), format!("{ayav} {s}"));
            }
        }
    }

    for (f, ayav) in [("E", "Ay"), ("O", "Av")] {
        for s in AC.chars() {
            rules.add(f.to_string(), s.to_string(), format!("A {s}"));
            rules.add(f.to_string(), s.to_string(), format!("{ayav} {s}"));
        }
    }
}

fn ru_khar(vowel: char, s: char) -> String {
    let f_result = match s {
        'c' | 'C' => "S",
        'w' | 'W' => "z",
        't' | 'T' => "s",
        _ => "H",
    };
    format!("{vowel}{f_result}")
}

/// Adds the optional change of visarga to a following sibilant (8.3.36 *vā śari*).
///
/// For example, `rAmas + Sete` can become either `rAmaH Sete` or `rAmaS Sete`.
fn add_sibilant_assimilation(rules: &mut Vec<Rule>, first: &str, vowel: char) {
    for s in "Szs".chars() {
        rules.add(first.to_string(), s.to_string(), format!("{vowel}{s} {s}"));
    }
}

/// Generates sandhi rules for when the first sound is "as".
fn as_sandhi(rules: &mut Vec<Rule>) {
    let first = "as";

    for s in AC.chars() {
        let result = match s {
            'a' => "o '".to_string(),
            _ => format!("a {s}"),
        };
        rules.add(first.to_string(), s.to_string(), result);
    }
    // For texts that don't write the avagraha, e.g. `rAmotra`.
    rules.add(first.to_string(), "a".to_string(), "o".to_string());

    for s in HAL.chars() {
        let f_result = if is_ghoshavat(s) {
            "o".to_string()
        } else {
            ru_khar('a', s)
        };
        rules.add(first.to_string(), s.to_string(), format!("{f_result} {s}"));
    }
    add_sibilant_assimilation(rules, first, 'a');

    // `s` in compounds like `namaskAra` and `puraskAra` (8.3.40, 8.3.46, etc.)
    for s in "kKpP".chars() {
        rules.add(first.to_string(), s.to_string(), format!("as {s}"));
    }
}

/// Generates sandhi rules for when the first sound is "As".
fn aas_sandhi(rules: &mut Vec<Rule>) {
    let first = "As";

    for s in AC.chars() {
        rules.add(first.to_string(), s.to_string(), format!("A {s}"));
    }

    for s in HAL.chars() {
        let f_result = if is_ghoshavat(s) {
            "A".to_string()
        } else {
            ru_khar('A', s)
        };
        rules.add(first.to_string(), s.to_string(), format!("{f_result} {s}"));
    }
    add_sibilant_assimilation(rules, first, 'A');
}

/// Generates sandhi rules for when the first sound is neither "as" nor "As".
fn other_s_sandhi(rules: &mut Vec<Rule>) {
    for f_vowel in "aAiIuUfFeEoO".chars() {
        for f_cons in "rs".chars() {
            let first = format!("{f_vowel}{f_cons}");
            if first == "as" || first == "As" {
                continue;
            }

            for s in AC.chars() {
                rules.add(first.clone(), s.to_string(), format!("{f_vowel}r {s}"));
            }

            for s in HAL.chars() {
                let f_result = if is_ghoshavat(s) {
                    match s {
                        'r' => to_dirgha(f_vowel).to_string(),
                        _ => format!("{f_vowel}r"),
                    }
                } else {
                    ru_khar(f_vowel, s)
                };
                rules.add(first.clone(), s.to_string(), format!("{f_result} {s}"));
            }
            add_sibilant_assimilation(rules, &first, f_vowel);

            // `z` in compounds like `nizPala` and `catuzpAda` (8.3.41, 8.3.45, etc.)
            if matches!(f_vowel, 'i' | 'u') {
                for s in "kKpP".chars() {
                    rules.add(first.clone(), s.to_string(), format!("{f_vowel}z {s}"));
                }
            }
        }
    }
}

/// Generates sandhi rules for when the first sound is "t".
fn t_sandhi(rules: &mut Vec<Rule>) {
    let first = "t".to_string();

    AC.chars().for_each(|s| {
        rules.add(first.clone(), s.to_string(), format!("d {s}"));
    });

    // The changes to `C` (8.4.63), `D` (8.4.62), and `n` (8.4.45) are all optional.
    rules.add(first.to_string(), "S".to_string(), "c C".to_string());
    rules.add(first.to_string(), "S".to_string(), "c S".to_string());

    rules.add(first.to_string(), "h".to_string(), "d D".to_string());
    rules.add(first.to_string(), "h".to_string(), "d h".to_string());

    "NYRnm".chars().for_each(|s| {
        rules.add(first.clone(), s.to_string(), format!("n {s}"));
        rules.add(first.clone(), s.to_string(), format!("d {s}"));
    });

    let cons = "gGcCjJwWqQdDbByrlv";
    cons.chars().for_each(|s| {
        let f_result = match s {
            'c' | 'C' => "c",
            'j' | 'J' => "j",
            'w' | 'W' => "w",
            'q' | 'Q' => "q",
            'l' => "l",
            _ => "d",
        };
        rules.add(first.clone(), s.to_string(), format!("{f_result} {s}"));
    });
}

/// Generates sandhi rules for when the first sound is "n", as well as the doubling of any final
/// "N", "R", or "n".
fn n_sandhi(rules: &mut Vec<Rule>) {
    let first = "n".to_string();

    // 8.3.32 Namo hrasvAd aci NamuR nityam
    for n in "NRn".chars() {
        for f in "aiu".chars() {
            for s in AC.chars() {
                rules.add(format!("{f}{n}"), s.to_string(), format!("{f}{n}{n} {s}"));
            }
        }
    }

    HAL.chars().for_each(|s| {
        let f_result = match s {
            'j' | 'J' | 'S' => "Y",
            'q' | 'Q' => "R",
            'l' => "~l",
            'c' | 'C' => "MS",
            'w' | 'W' => "Mz",
            't' | 'T' => "Ms",
            _ => return,
        };
        rules.add(first.clone(), s.to_string(), format!("{f_result} {s}"));
    });

    // 8.3.31 (optional t-Agama) with 8.4.63, e.g. `tAn + SatrUn -> tAY CatrUn`
    rules.add(first.clone(), "S".to_string(), "Y C".to_string());

    // For encodings that don't use nasal vowels, as a fallback.
    rules.add(first.clone(), "l".to_string(), "Ml l".to_string());

    "NYRnm".chars().for_each(|s| {
        rules.add(first.clone(), s.to_string(), format!("n {s}"));
    });
}

/// Generates sandhi rules for when the first sound is "m".
fn m_sandhi(rules: &mut Vec<Rule>) {
    HAL.chars().for_each(|s| {
        rules.add(
            "m".to_string(),
            s.to_string(),
            "M ".to_string() + &s.to_string(),
        );
    });

    // 8.4.58, 8.4.59: the anusvara optionally becomes the nasal of the following stop's class.
    for (nasal, stops) in [
        ('N', "kKgG"),
        ('Y', "cCjJ"),
        ('R', "wWqQ"),
        ('n', "tTdD"),
        ('m', "pPbB"),
    ] {
        for s in stops.chars() {
            rules.add("m".to_string(), s.to_string(), format!("{nasal} {s}"));
        }
    }
}

/// Generates sandhi rules for when the first sound is "k", "w", or "p".
fn other_cons_sandhi(rules: &mut Vec<Rule>) {
    for f in "kwp".chars() {
        let voiced = AC.chars().chain(HAL.chars()).filter(|c| is_ghoshavat(*c));
        voiced.for_each(|s| {
            let f_result = if is_anunasika(s) {
                match f {
                    'k' => 'N',
                    'w' => 'R',
                    'p' => 'm',
                    _ => panic!("Unexpected char"),
                }
            } else {
                match f {
                    'k' => 'g',
                    'w' => 'q',
                    'p' => 'b',
                    _ => panic!("Unexpected char"),
                }
            };
            let s_result = if s == 'h' {
                match f {
                    'k' => 'G',
                    'w' => 'Q',
                    'p' => 'B',
                    _ => panic!("Unknown h value"),
                }
            } else {
                s
            };
            rules.add(
                f.to_string(),
                s.to_string(),
                format!("{f_result} {s_result}"),
            );
        });
    }
}

/// Generates sandhi rules for when the first sound is a vowel.
fn ac_sandhi(rules: &mut Vec<Rule>) {
    a_sandhi(rules);
    ik_sandhi(rules);
    ec_sandhi(rules);

    for f in "aiufx".chars() {
        rules.add(f.to_string(), "C".to_string(), format!("{f} cC"));
    }
}

/// Generates sandhi rules for when the first sound is a visarga.
fn visarga_sandhi(rules: &mut Vec<Rule>) {
    as_sandhi(rules);
    aas_sandhi(rules);
    other_s_sandhi(rules);

    // Useful when the input has sandhi inconsistently applied, e.g. "pARqavAH cEva"
    rules.add("s".to_string(), "".to_string(), "H".to_string());
}

/// Generates sandhi rules for when the first sound is a consonant.
fn hal_sandhi(rules: &mut Vec<Rule>) {
    t_sandhi(rules);
    n_sandhi(rules);
    m_sandhi(rules);
    other_cons_sandhi(rules);
}

/// Creates a comprehensive list of sandhi rules. Each rule appears exactly once.
pub fn generate_rules() -> Vec<Rule> {
    let mut rules = Vec::new();

    ac_sandhi(&mut rules);
    visarga_sandhi(&mut rules);
    hal_sandhi(&mut rules);

    let mut seen = FxHashSet::default();
    rules.retain(|r| seen.insert(r.clone()));

    rules
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_savarna_ac() {
        assert!(is_savarna_ac('a', 'a'));
        assert!(is_savarna_ac('A', 'a'));
        assert!(is_savarna_ac('a', 'A'));
        assert!(is_savarna_ac('A', 'A'));
        assert!(!is_savarna_ac('a', 'k'));
        assert!(!is_savarna_ac('a', 'i'));
    }

    /// Returns all results that the generated rules give for `first + second`.
    fn results_for(first: &str, second: &str) -> Vec<String> {
        generate_rules()
            .iter()
            .filter(|r| r.first() == first && r.second() == second)
            .map(|r| r.result().to_string())
            .collect()
    }

    #[test]
    fn test_n_sandhi_does_not_copy_t_rules() {
        // `n + S` becomes `Y S` (8.4.40) or `Y C` (8.3.31, 8.4.63) but never `c C`, which is the
        // rule for `t + S`.
        assert_eq!(results_for("n", "S"), vec!["Y S", "Y C"]);
        // `n + h` is unchanged, so no rule should be generated. In particular, it must not
        // become `d D` as in `t + h`, which would turn "tAn hatvA" into "tAd DatvA".
        assert!(results_for("n", "h").is_empty());
        // The `t` rules are still correct.
        assert!(results_for("t", "S").contains(&"c C".to_string()));
        assert!(results_for("t", "h").contains(&"d D".to_string()));
    }

    #[test]
    fn test_ec_sandhi() {
        assert_eq!(results_for("e", "a"), vec!["e '", "e"]);
        assert_eq!(results_for("e", "i"), vec!["a i", "ay i"]);
        assert_eq!(results_for("o", "a"), vec!["o '", "o"]);
        assert_eq!(results_for("o", "i"), vec!["a i", "av i"]);
        assert_eq!(results_for("E", "a"), vec!["A a", "Ay a"]);
        assert_eq!(results_for("O", "a"), vec!["A a", "Av a"]);
    }

    #[test]
    fn test_visarga_sandhi() {
        assert_eq!(results_for("as", "a"), vec!["o '", "o"]);
        assert_eq!(results_for("as", "k"), vec!["aH k", "as k"]);
        assert_eq!(results_for("as", "S"), vec!["aH S", "aS S"]);
        assert_eq!(results_for("As", "z"), vec!["AH z", "Az z"]);
        assert_eq!(results_for("is", "s"), vec!["iH s", "is s"]);
        assert_eq!(results_for("is", "P"), vec!["iH P", "iz P"]);
        assert_eq!(results_for("ur", "p"), vec!["uH p", "uz p"]);
        // No `z` after other vowels.
        assert_eq!(results_for("es", "p"), vec!["eH p"]);
    }

    #[test]
    fn test_t_sandhi() {
        assert_eq!(results_for("t", "S"), vec!["c C", "c S"]);
        assert_eq!(results_for("t", "h"), vec!["d D", "d h"]);
        assert_eq!(results_for("t", "m"), vec!["n m", "d m"]);
    }

    #[test]
    fn test_final_nasal_doubling() {
        assert_eq!(results_for("in", "i"), vec!["inn i"]);
        assert_eq!(results_for("un", "a"), vec!["unn a"]);
        assert_eq!(results_for("aN", "A"), vec!["aNN A"]);
        assert_eq!(results_for("aR", "I"), vec!["aRR I"]);
        // Only after a short vowel.
        assert!(results_for("An", "a").is_empty());
    }

    #[test]
    fn test_m_sandhi() {
        assert_eq!(results_for("m", "g"), vec!["M g", "N g"]);
        assert_eq!(results_for("m", "c"), vec!["M c", "Y c"]);
        assert_eq!(results_for("m", "q"), vec!["M q", "R q"]);
        assert_eq!(results_for("m", "t"), vec!["M t", "n t"]);
        assert_eq!(results_for("m", "B"), vec!["M B", "m B"]);
        assert_eq!(results_for("m", "y"), vec!["M y"]);
    }

    #[test]
    fn test_other_cons_sandhi() {
        assert_eq!(results_for("k", "I"), vec!["g I"]);
        assert_eq!(results_for("w", "A"), vec!["q A"]);
        assert_eq!(results_for("p", "a"), vec!["b a"]);
        assert_eq!(results_for("k", "m"), vec!["N m"]);
        assert_eq!(results_for("k", "h"), vec!["g G"]);
        assert!(results_for("k", "t").is_empty());
    }

    #[test]
    fn test_generate_rules_is_unique() {
        let rules = generate_rules();
        let unique: FxHashSet<_> = rules.iter().collect();
        assert_eq!(rules.len(), unique.len());
    }
}
