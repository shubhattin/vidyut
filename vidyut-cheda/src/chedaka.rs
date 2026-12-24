use crate::errors::Result;
use crate::normalize_text;
use crate::scoring::{Model, POSTag, StateCode};
use crate::sounds;
use crate::strict_mode;
use compact_str::CompactString;
use priority_queue::PriorityQueue;
use rustc_hash::FxHashMap;
use std::path::{Path, PathBuf};
use vidyut_kosha::entries::PadaEntry;
use vidyut_kosha::Kosha;
use vidyut_sandhi::{Split, Splitter};

/// A Sanskrit word and its data.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Token<'a> {
    /// The underlying text of the given word.
    pub(crate) text: CompactString,
    /// The data associated with this word.
    pub(crate) data: Option<PadaEntry<'a>>,
}

/// A small cache that stores all tokens seen during a segmentation.
#[derive(Debug, Default)]
pub(crate) struct TokenPool<'a> {
    tokens: Vec<Token<'a>>,
}

/// Stores the best phrases that we have seen during a segmentation.
///
/// `cache[remaining][state]` is the best phrase that has `remaining` left to process and whose last
/// word has the state `state`. Our score for a word depends on the state of the word before it, so
/// two phrases are rivals only if their last words share the same state.
#[derive(Debug, Default)]
struct ViterbiCache(FxHashMap<String, FxHashMap<StateCode, Phrase>>);

/// Represents an in-progress segment of a phrase.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Phrase {
    /// The words that we've recognized so far.
    pub tokens: Vec<usize>,
    /// The text we still need to process.
    pub remaining: String,
    /// The score associated with this in-progress solution.
    pub score: i32,
}

pub(crate) struct Config {
    vidyut_base_path: PathBuf,
}

pub struct Chedaka {
    sandhi: Splitter,
    kosha: Kosha,
    model: Model,
}

impl<'a> TokenPool<'a> {
    /// Creates a new pool.
    pub fn new() -> Self {
        Self::default()
    }

    /// Inserts the given token into the pool and returns its index.
    pub fn insert(&mut self, token: Token<'a>) -> usize {
        self.tokens.push(token);
        self.tokens.len() - 1
    }

    /// Returns the token corresponding to the given index, if one exists.
    pub fn get(&self, index: usize) -> Option<&Token> {
        self.tokens.get(index)
    }
}

impl ViterbiCache {
    /// Inserts `phrase` if it is better than all of its rivals, and returns whether it was inserted.
    fn insert_if_best(&mut self, phrase: &Phrase, state: StateCode) -> bool {
        // Avoid cloning `remaining` if we've already seen it.
        if let Some(states) = self.0.get_mut(&phrase.remaining) {
            match states.get(&state) {
                Some(rival) if rival.score >= phrase.score => return false,
                _ => {
                    states.insert(state, phrase.clone());
                }
            }
        } else {
            let mut states = FxHashMap::default();
            states.insert(state, phrase.clone());
            self.0.insert(phrase.remaining.clone(), states);
        }
        true
    }

    /// Returns the best phrase that has no text left to process.
    fn best_solution(&self) -> Option<&Phrase> {
        self.0.get("")?.values().max_by_key(|s| s.score)
    }
}

impl Phrase {
    /// Create a new state.
    pub const fn new(text: String) -> Self {
        Self {
            tokens: Vec::new(),
            remaining: text,
            // log_10(1) = 0
            score: 0,
        }
    }
}

impl<'a> Token<'a> {
    /// Creates a new `Token`.
    pub fn new(text: &str, data: PadaEntry<'a>) -> Self {
        Self {
            text: CompactString::from(text),
            data: Some(data),
        }
    }

    /// The plain text of this word.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The information we have about this word.
    pub fn data(&self) -> &Option<PadaEntry> {
        &self.data
    }

    pub fn lemma(&self) -> &str {
        match &self.data {
            Some(data) => data.lemma().unwrap_or(""),
            _ => "",
        }
    }

    pub fn pos_tag(&self) -> POSTag {
        match &self.data {
            Some(PadaEntry::Subanta(s)) => {
                if s.pratipadika_entry().is_avyaya() {
                    POSTag::Avyaya
                } else {
                    POSTag::Subanta
                }
            }
            Some(PadaEntry::Tinanta(_)) => POSTag::Tinanta,
            _ => POSTag::Unknown,
        }
    }
}

impl Config {
    pub fn new(path: &Path) -> Self {
        Self {
            vidyut_base_path: path.to_path_buf(),
        }
    }

    pub fn sandhi_rules(&self) -> PathBuf {
        self.vidyut_base_path.join("sandhi/rules.csv")
    }

    pub fn kosha_path(&self) -> PathBuf {
        self.vidyut_base_path.join("kosha")
    }

    pub fn model_path(&self) -> PathBuf {
        self.vidyut_base_path.join("cheda/model.msgpack")
    }
}

impl Chedaka {
    /// Creates a segmenter from the given input data.
    pub fn new(path: &Path) -> Result<Self> {
        let config = Config {
            vidyut_base_path: path.to_path_buf(),
        };

        Ok(Chedaka {
            sandhi: Splitter::from_csv(config.sandhi_rules())?,
            kosha: Kosha::new(config.kosha_path())?,
            model: Model::read(&config.model_path())?,
        })
    }

    /// Creates a segmenter from already-loaded parts, e.g. a kosha built with
    /// [`Kosha::from_bytes`] and a model read with [`Model::from_bytes`].
    pub fn from_parts(sandhi: Splitter, kosha: Kosha, model: Model) -> Self {
        Chedaka {
            sandhi,
            kosha,
            model,
        }
    }

    /// Returns a reference to this chedaka's underlying kosha.
    ///
    /// We provide this method so that callers who want direct access to a kosha can reuse the
    /// instance here instead of creating a new one.
    pub fn kosha(&self) -> &Kosha {
        &self.kosha
    }

    /// Returns a reference to this chedaka's underlying model.
    pub fn model(&self) -> &Model {
        &self.model
    }

    /// Segments the input text into tokens.
    pub fn run<'a>(&'a self, input_text: &str) -> Result<Vec<Token<'a>>> {
        if !input_text.is_ascii() {
            return Err(crate::Error::NonAsciiText);
        }

        let normalized_text = normalize_text::normalize(input_text);
        let initial_state = Phrase::new(normalized_text.to_string());

        let mut pq = PriorityQueue::new();
        let mut word_cache: FxHashMap<String, Vec<Option<PadaEntry<'a>>>> = FxHashMap::default();
        let mut token_pool: TokenPool<'a> = TokenPool::new();

        let mut viterbi_cache = ViterbiCache::default();

        let score = initial_state.score;
        pq.push(initial_state, score);

        while let Some((cur, cur_score)) = pq.pop() {
            // The best solution remaining is complete, so we can stop here.
            //
            // Our current scoring model is a probabilistic model that adjusts the probability of a
            // solution by multiplying it by other probabilities. Since a probability is at most 1, a
            // partial score in a probabilistic model can never increase; in practice, it will only
            // decrease as more and more terms are added.
            //
            // In other words, a solution's score can only decrease as we add more words to it.
            //
            // If we see a complete solution in our priority queue with score C, we thus know that all
            // solutions following it both (a) have a score equal or lower to C due to the nature of
            // priority queues and (b) cannot possibly produce a result better than C per our result
            // above.
            //
            // So once we find a finished solution in our priority queue, we can suspend execution.
            if cur.remaining.is_empty() {
                break;
            }

            // Non-Sanskrit token: emit and continue.
            if cur.remaining.starts_with(|c| !sounds::is_sanskrit(c)) {
                let mut new = match cur.remaining.split_once(' ') {
                    Some((first, second)) => {
                        let mut new = Phrase {
                            tokens: cur.tokens.clone(),
                            remaining: second.to_string(),
                            // HACK: this is buggy -- scoring based on cur score set here?
                            score: cur_score,
                        };
                        let i = token_pool.insert(Token {
                            text: CompactString::from(first),
                            data: None,
                        });
                        new.tokens.push(i);
                        new
                    }
                    None => {
                        let mut new = Phrase {
                            tokens: cur.tokens.clone(),
                            remaining: "".to_string(),
                            // HACK: this is buggy -- scoring based on cur score set here?
                            score: cur_score,
                        };
                        let i = token_pool.insert(Token {
                            text: CompactString::from(cur.remaining),
                            data: None,
                        });
                        new.tokens.push(i);
                        new
                    }
                };

                new.score = self.model.score(&new, &token_pool);
                let state = self.model.to_state_code(&None);
                if viterbi_cache.insert_if_best(&new, state) {
                    let new_score = new.score;
                    pq.push(new, new_score);
                }
                continue;
            }

            // A clumsy workaround because I'm not sure how to set up the iterator types here.
            let no_results = Vec::new();

            for split in self.sandhi.split_all(&cur.remaining) {
                if !split.is_valid() || split.is_recursive(&cur.remaining) {
                    continue;
                }

                let first = split.first();
                let second = split.second();
                self.analyze_pada(first, &split, &mut word_cache)?;

                for artha in word_cache.get(first).unwrap_or(&no_results) {
                    if !strict_mode::is_valid_word(&cur, &token_pool, &split, artha) {
                        continue;
                    }

                    let mut new = Phrase {
                        tokens: cur.tokens.clone(),
                        remaining: second.to_string(),
                        // HACK: this is buggy -- scoring based on cur score set here?
                        score: cur_score,
                    };
                    let i = token_pool.insert(Token {
                        text: CompactString::from(first),
                        data: artha.clone(),
                    });
                    new.tokens.push(i);
                    new.score = self.model.score(&new, &token_pool);

                    let state = self.model.to_state_code(artha);
                    if viterbi_cache.insert_if_best(&new, state) {
                        let new_score = new.score;
                        pq.push(new, new_score);
                    }
                }
            }
        }

        // Return the best result we could find above.
        let Some(best) = viterbi_cache.best_solution() else {
            return Ok(Vec::new());
        };

        let mut ret = Vec::new();
        for i in &best.tokens {
            let token = token_pool.get(*i).expect("present").clone();

            // Do this goofy round-trip to avoid lifetime complaints.
            let data = match token.data {
                Some(data) => {
                    let packed_data = self.kosha.pack(&data).expect("ok");
                    Some(self.kosha.unpack(packed_data).expect("ok"))
                }
                None => None,
            };

            ret.push(Token {
                text: token.text,
                data,
            });
        }
        Ok(ret)
    }

    // FIXME: better as an iterator, but hard to implement. For now, update statefully then iterate in
    // caller.
    fn analyze_pada<'a>(
        &'a self,
        text: &str,
        split: &Split,
        cache: &mut FxHashMap<String, Vec<Option<PadaEntry<'a>>>>,
    ) -> Result<()> {
        if !cache.contains_key(text) {
            let mut added = Vec::new();

            for entry in self.kosha.get_all(text) {
                added.push(Some(entry));
            }

            // Add the option to skip an entire chunk. (For typos, junk, etc.)
            if split.is_end_of_chunk() || text.starts_with(|c| !sounds::is_sanskrit(c)) {
                added.push(None);
            }

            cache.insert(text.to_string(), added);
        };
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scoring::{ModelBuilder, State};
    use vidyut_kosha::entries::{PratipadikaEntry, SubantaEntry};
    use vidyut_kosha::Builder;
    use vidyut_prakriya::args::{Linga, Pratipadika, Slp1String, Vacana, Vibhakti};
    use vidyut_sandhi::{generate_rules, SplitsMap};

    const PUM: Linga = Linga::Pum;
    const EKA: Vacana = Vacana::Eka;

    /// Creates a chedaka that knows the given masculine singular words.
    fn create_chedaka(words: &[(&str, &str, Vibhakti)], model: ModelBuilder) -> Chedaka {
        let dir = tempfile::tempdir().expect("ok");

        let mut kosha = Builder::new(dir.path()).expect("ok");
        let mut words = words.to_vec();
        words.sort();
        for (text, stem, vibhakti) in words {
            let phit = Pratipadika::basic(Slp1String::from(stem).expect("ok"));
            let Pratipadika::Basic(basic) = &phit else {
                unreachable!()
            };
            let entry = PratipadikaEntry::basic(basic, &[PUM]);
            kosha.register_pratipadika_entry(&entry);
            let entry = SubantaEntry::new(entry, PUM, vibhakti, EKA);
            kosha.insert(text, &entry.into()).expect("ok");
        }
        kosha.finish().expect("ok");

        model.write_model(dir.path()).expect("ok");

        let mut map = SplitsMap::new();
        for r in generate_rules() {
            let value = (r.first().to_string(), r.second().to_string());
            map.insert(r.result().to_string(), value.clone());
            map.insert(r.result().replace(' ', ""), value);
        }

        Chedaka::from_parts(
            Splitter::from_map(map),
            Kosha::new(dir.path()).expect("ok"),
            Model::read(&dir.path().join("cheda/model.msgpack")).expect("ok"),
        )
    }

    fn texts(tokens: &[Token]) -> Vec<String> {
        tokens.iter().map(|t| t.text().to_string()).collect()
    }

    #[test]
    fn test_viterbi_cache() {
        let phrase = |tokens: &[usize], score| Phrase {
            tokens: tokens.to_vec(),
            remaining: "".to_string(),
            score,
        };
        let model = Model::new();
        let s1 = model.to_state_code(&None);
        let s2 = StateCode::default();
        assert_ne!(s1, s2);

        let mut cache = ViterbiCache::default();
        assert!(cache.insert_if_best(&phrase(&[1], -10), s1));
        // Same state, but no improvement.
        assert!(!cache.insert_if_best(&phrase(&[2], -10), s1));
        assert!(!cache.insert_if_best(&phrase(&[3], -11), s1));
        // Different state, so not a rival.
        assert!(cache.insert_if_best(&phrase(&[4], -20), s2));
        assert_eq!(cache.best_solution().expect("present").tokens, vec![1]);
        // Same state, with improvement.
        assert!(cache.insert_if_best(&phrase(&[5], -5), s2));
        assert_eq!(cache.best_solution().expect("present").tokens, vec![5]);
    }

    #[test]
    fn test_run_keeps_best_phrase_for_each_state() {
        use Vibhakti::*;

        // `padam` is ambiguous between two states. Its own score favors `Prathama`, but the word
        // that follows it makes `Dvitiya` the better choice.
        let state = |v| State::Subanta(PUM, v, EKA);
        let mut model = ModelBuilder::new();
        for _ in 0..60 {
            model.count_transition(State::Initial, state(Prathama));
        }
        for _ in 0..40 {
            model.count_transition(State::Initial, state(Dvitiya));
        }
        for _ in 0..99 {
            model.count_transition(state(Prathama), state(Saptami));
        }
        model.count_transition(state(Prathama), state(Trtiya));
        model.count_transition(state(Dvitiya), state(Trtiya));
        for lemma in ["pada", "gata"] {
            model.count_emission(state(Prathama), lemma.to_string());
        }

        let chedaka = create_chedaka(
            &[
                ("padam", "pada", Prathama),
                ("padam", "pada", Dvitiya),
                ("gatena", "gata", Trtiya),
            ],
            model,
        );

        let tokens = chedaka.run("padam gatena").expect("ok");
        assert_eq!(texts(&tokens), vec!["padam", "gatena"]);
        let vibhakti = match tokens[0].data() {
            Some(PadaEntry::Subanta(s)) => s.vibhakti(),
            _ => panic!("Expected subanta"),
        };
        assert_eq!(vibhakti, Dvitiya);
    }

    #[test]
    fn test_run_with_final_anusvara() {
        let mut model = ModelBuilder::new();
        for v in [Vibhakti::Dvitiya, Vibhakti::Panchami] {
            let state = State::Subanta(PUM, v, EKA);
            model.count_transition(State::Initial, state);
            model.count_emission(state, "Dana".to_string());
            model.count_emission(state, "Darma".to_string());
        }
        let chedaka = create_chedaka(
            &[
                ("DanAt", "Dana", Vibhakti::Panchami),
                ("Darmam", "Darma", Vibhakti::Dvitiya),
            ],
            model,
        );

        for text in ["DanAdDarmaM", "DanAdDarmam", "DanAt DarmaM"] {
            let tokens = chedaka.run(text).expect("ok");
            assert_eq!(texts(&tokens), vec!["DanAt", "Darmam"], "{text}");
        }
        for text in ["DarmaM DanAt", "DarmaM . DanAt"] {
            let tokens = chedaka.run(text).expect("ok");
            assert_eq!(tokens[0].text(), "Darmam", "{text}");
        }
    }
}
