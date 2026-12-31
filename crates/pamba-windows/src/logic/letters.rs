//! The letters a platform's access keys take: one for each control of a scope that can be reached
//! by its letter, unique in the scope, and kept by a control for as long as it stands there.
//!
//! A scope is what the platform shows letters over at once: a window, or a menu, flyout or dialog
//! standing open. A control's letter is the one its program names, else one from its words by
//! Microsoft's rule for access keys: the first letter, then the first letter of each later word,
//! then its consonants, then its vowels, never `I`, `L` or `O`, which read as `1` and `0`.

use std::collections::{HashMap, HashSet};

/// How a control's letter is chosen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    /// From its words, by Microsoft's rule.
    Derived,
    /// The letter its program names.
    Named(char),
    /// None: its words are the record's own, as a visit named by its client, and the letters go to
    /// commands.
    Withheld,
}

/// A control of a scope, in the scope's reading order: the key its letter is given back by, the
/// words it shows, and how its letter is chosen. From one lettering to the next a control is known
/// by its words, which no other control of the scope that takes a letter from them shows: a
/// platform that makes a control anew for the same words leaves it its letter.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Control<K> {
    key: K,
    words: String,
    choice: Choice,
}

impl<K> Control<K> {
    /// The control given back as `key`, showing `words`.
    pub fn new(key: K, words: impl Into<String>, choice: Choice) -> Self {
        Self {
            key,
            words: words.into(),
            choice,
        }
    }
}

/// What a lettering gave: each control's letter, in the order the controls were given, and the
/// controls whose named letter another took first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lettered<K> {
    /// Each control and its letter, none where it takes none.
    pub letters: Vec<(K, Option<char>)>,
    /// The controls given a letter their program named that another control of the scope holds:
    /// each was given one by the rule instead.
    pub taken: Vec<K>,
}

/// The letters a scope's controls hold, by their words, kept from one lettering to the next.
#[derive(Clone, Debug, Default)]
pub struct Scope {
    held: HashMap<String, char>,
}

/// Letters that read as figures, which Microsoft's rule leaves out.
const LOOK_ALIKES: [char; 3] = ['I', 'L', 'O'];

impl Scope {
    /// Letters `controls`, the scope's controls in its reading order, none of them taking a letter
    /// of `reserved`, which the window binds to keys of its own.
    ///
    /// A named letter comes first: a control standing with it keeps it, and the first in reading
    /// order of those arriving with it takes it; another named the same letter is taken by the
    /// rule and told in [`Lettered::taken`]. A control standing with a letter from its words keeps
    /// it while it is still free; one arriving takes the first free letter its words give. A
    /// control whose words another control of the scope also shows takes none from its words, and
    /// a withheld control none at all.
    pub fn letter<K: Clone>(&mut self, controls: &[Control<K>], reserved: &[char]) -> Lettered<K> {
        let mut used: HashSet<char> = reserved.iter().map(|letter| upper(*letter)).collect();
        let repeated = repeated(controls);
        let mut letters: Vec<Option<char>> = vec![None; controls.len()];
        let mut by_rule: Vec<bool> = controls
            .iter()
            .map(|control| control.choice == Choice::Derived)
            .collect();
        let mut arriving = vec![false; controls.len()];
        let mut taken = Vec::new();
        // Named letters: those standing with them first, then those arriving, in reading order.
        for (control, slot) in controls.iter().zip(&mut letters) {
            if let Choice::Named(letter) = control.choice {
                let letter = upper(letter);
                if self.held.get(&words_of(&control.words)) == Some(&letter) && used.insert(letter)
                {
                    *slot = Some(letter);
                }
            }
        }
        for ((control, slot), rule) in controls.iter().zip(&mut letters).zip(&mut by_rule) {
            if let Choice::Named(letter) = control.choice
                && slot.is_none()
            {
                let letter = upper(letter);
                if used.insert(letter) {
                    *slot = Some(letter);
                } else {
                    taken.push(control.key.clone());
                    *rule = true;
                }
            }
        }
        // Letters from words: those standing keep theirs while free, then those arriving.
        for (((control, slot), rule), arrives) in controls
            .iter()
            .zip(&mut letters)
            .zip(&by_rule)
            .zip(&mut arriving)
        {
            if !*rule || repeated.contains(&words_of(&control.words)) {
                continue;
            }
            match self.held.get(&words_of(&control.words)) {
                Some(&letter)
                    if candidates(&control.words).contains(&letter) && used.insert(letter) =>
                {
                    *slot = Some(letter);
                }
                _ => *arrives = true,
            }
        }
        for ((control, slot), arrives) in controls.iter().zip(&mut letters).zip(&arriving) {
            if *arrives {
                *slot = candidates(&control.words)
                    .into_iter()
                    .find(|letter| used.insert(*letter));
            }
        }
        self.held = controls
            .iter()
            .zip(&letters)
            .filter_map(|(control, letter)| letter.map(|letter| (words_of(&control.words), letter)))
            .collect();
        Lettered {
            letters: controls
                .iter()
                .map(|control| control.key.clone())
                .zip(letters)
                .collect(),
            taken,
        }
    }
}

fn upper(letter: char) -> char {
    letter.to_uppercase().next().unwrap_or(letter)
}

/// Words as compared for their repeating: trimmed, each run of spaces one, in lower case.
fn words_of(words: &str) -> String {
    words
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/// The words more than one of `controls` shows.
fn repeated<K>(controls: &[Control<K>]) -> HashSet<String> {
    let mut seen = HashSet::new();
    let mut twice = HashSet::new();
    for control in controls {
        let words = words_of(&control.words);
        if !words.is_empty() && !seen.insert(words.clone()) {
            twice.insert(words);
        }
    }
    twice
}

/// The letters `words` offer, in the order Microsoft's rule tries them.
fn candidates(words: &str) -> Vec<char> {
    let letters = |word: &str| -> Vec<char> {
        word.chars()
            .filter(|character| character.is_alphabetic())
            .map(upper)
            .collect()
    };
    let words: Vec<Vec<char>> = words.split_whitespace().map(letters).collect();
    let vowel = |letter: &char| "AEIOUY".contains(*letter);
    let mut order: Vec<char> = Vec::new();
    order.extend(words.iter().filter_map(|word| word.first().copied()));
    order.extend(words.iter().flatten().filter(|letter| !vowel(letter)));
    order.extend(words.iter().flatten().filter(|letter| vowel(letter)));
    let mut seen = HashSet::new();
    order
        .into_iter()
        .filter(|letter| !LOOK_ALIKES.contains(letter) && seen.insert(*letter))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{Choice, Control, Lettered, Scope};

    fn derived(key: &'static str, words: &str) -> Control<&'static str> {
        Control::new(key, words, Choice::Derived)
    }

    fn letters(lettered: &Lettered<&'static str>) -> Vec<(&'static str, Option<char>)> {
        lettered.letters.clone()
    }

    #[test]
    fn each_takes_its_first_free_letter_by_microsofts_rule() {
        let mut scope = Scope::default();
        let lettered = scope.letter(
            &[
                derived("check", "Check in"),
                derived("cancel", "Cancel"),
                derived("charge", "Charge client"),
                derived("info", "Info"),
            ],
            &[],
        );
        // Check in: C. Cancel: its next consonant, N. Charge client: the next word's first, C
        // taken, so its consonants: H. Info: I reads as 1, so N, taken, then F.
        assert_eq!(
            letters(&lettered),
            [
                ("check", Some('C')),
                ("cancel", Some('N')),
                ("charge", Some('H')),
                ("info", Some('F'))
            ]
        );
    }

    #[test]
    fn a_letter_the_window_binds_is_never_given() {
        let mut scope = Scope::default();
        let lettered = scope.letter(&[derived("find", "Find")], &['f']);
        assert_eq!(letters(&lettered), [("find", Some('N'))]);
    }

    /// A program may put the things done most on figures, so that the key stays where the words
    /// change: a figure it names is kept as named, and no press takes a figure from its words.
    #[test]
    fn a_figure_a_program_names_is_kept_and_none_is_taken_from_words() {
        let mut scope = Scope::default();
        let lettered = scope.letter(
            &[
                Control::new("weigh", "Weigh", Choice::Named('1')),
                Control::new("label", "Print its label", Choice::Named('2')),
                derived("bay", "Bay 3"),
            ],
            &[],
        );
        assert_eq!(
            letters(&lettered),
            [
                ("weigh", Some('1')),
                ("label", Some('2')),
                ("bay", Some('B'))
            ]
        );
    }

    #[test]
    fn repeated_words_take_no_letter_from_them() {
        let mut scope = Scope::default();
        let lettered = scope.letter(
            &[
                derived("pay-1", "Pay"),
                derived("pay-2", " pay "),
                Control::new("pay-3", "Pay", Choice::Named('Y')),
                derived("print", "Print"),
            ],
            &[],
        );
        assert_eq!(
            letters(&lettered),
            [
                ("pay-1", None),
                ("pay-2", None),
                ("pay-3", Some('Y')),
                ("print", Some('P'))
            ]
        );
    }

    #[test]
    fn a_withheld_control_takes_none() {
        let mut scope = Scope::default();
        let lettered = scope.letter(&[Control::new("visit", "Amina", Choice::Withheld)], &[]);
        assert_eq!(letters(&lettered), [("visit", None)]);
    }

    #[test]
    fn a_letter_stays_with_its_control_when_another_arrives_before_it() {
        let mut scope = Scope::default();
        scope.letter(&[derived("check", "Check in")], &[]);
        let lettered = scope.letter(
            &[derived("call", "Call client"), derived("check", "Check in")],
            &[],
        );
        // Call client's C is Check in's, which stood first; L reads as 1, so N.
        assert_eq!(
            letters(&lettered),
            [("call", Some('N')), ("check", Some('C'))]
        );
    }

    #[test]
    fn a_control_drawn_anew_with_the_same_words_keeps_its_letter() {
        let mut scope = Scope::default();
        scope.letter(&[derived("first", "Check in")], &[]);
        // The platform made every control anew, as a list that reuses its elements by place does
        // when one is put above the rest.
        let lettered = scope.letter(
            &[
                derived("second", "Call client"),
                derived("third", "Check in"),
            ],
            &[],
        );
        assert_eq!(
            letters(&lettered),
            [("second", Some('N')), ("third", Some('C'))]
        );
    }

    #[test]
    fn a_letter_named_twice_goes_to_the_first_and_the_second_is_told() {
        let mut scope = Scope::default();
        let lettered = scope.letter(
            &[
                Control::new("check", "Check in", Choice::Named('k')),
                Control::new("keep", "Keep for later", Choice::Named('K')),
            ],
            &[],
        );
        assert_eq!(
            letters(&lettered),
            [("check", Some('K')), ("keep", Some('F'))]
        );
        assert_eq!(lettered.taken, ["keep"]);
    }
}
