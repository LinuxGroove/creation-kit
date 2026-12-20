//! Words players see, kept tidy and kind: the list of words to hide or
//! flag (`Words`), with look-alike spellings folded, and `tidy` for one line
//! of text. Games hide listed words in chat and names; their markets find
//! them in what's shared, and both read the same list the same way.

use std::collections::HashSet;

/// The words every game starts from (`words.txt`), when a server or market
/// hasn't been given its own.
pub const BUNDLED: &str = include_str!("../words.txt");

/// Words to hide or look for: whole words, and words starting with a listed
/// one (a line `word*`), after folding look-alikes. `#` starts a comment.
/// `Words::default()` is an empty list; `Words::bundled()` is `BUNDLED`.
#[derive(Default, Clone, Debug)]
pub struct Words {
    whole: HashSet<String>,
    starts: Vec<String>,
}

impl Words {
    pub fn parse(text: &str) -> Words {
        let mut w = Words::default();
        for line in text.lines() {
            let l = line.split('#').next().unwrap_or("").trim().to_lowercase();
            if l.is_empty() {
                continue;
            }
            match l.strip_suffix('*') {
                Some(p) => w.starts.push(fold(p)),
                None => {
                    w.whole.insert(fold(&l));
                }
            }
        }
        w
    }

    /// The list that comes with the kit.
    pub fn bundled() -> Words {
        Words::parse(BUNDLED)
    }

    pub fn is_empty(&self) -> bool {
        self.whole.is_empty() && self.starts.is_empty()
    }

    /// The listed word a word matches, folded, if any.
    fn hit(&self, word: &str) -> Option<String> {
        let f = fold(word);
        if self.whole.contains(&f) {
            return Some(f);
        }
        self.starts.iter().find(|s| f.starts_with(s.as_str())).cloned()
    }

    /// Whether a word is listed.
    pub fn listed(&self, word: &str) -> bool {
        self.hit(word).is_some()
    }

    /// The text with every listed word starred out.
    pub fn mask(&self, text: &str) -> String {
        let mut out = String::with_capacity(text.len());
        let mut word = String::new();
        let flush = |word: &mut String, out: &mut String| {
            if !word.is_empty() {
                if self.listed(word) {
                    out.extend(word.chars().map(|_| '*'));
                } else {
                    out.push_str(word);
                }
                word.clear();
            }
        };
        for c in text.chars() {
            if in_word(c) {
                word.push(c);
            } else {
                flush(&mut word, &mut out);
                out.push(c);
            }
        }
        flush(&mut word, &mut out);
        out
    }

    /// The listed words found in some text, each once, as listed (folded),
    /// so a moderator sees which one matched.
    pub fn find(&self, text: &str) -> Vec<String> {
        let mut found = Vec::new();
        for word in text.split(|c: char| !in_word(c)) {
            if word.is_empty() {
                continue;
            }
            if let Some(hit) = self.hit(word).filter(|h| !found.contains(h)) {
                found.push(hit);
            }
        }
        found
    }
}

/// Letters, digits, and the symbols that stand in for letters.
fn in_word(c: char) -> bool {
    c.is_alphanumeric() || "@$".contains(c)
}

/// Lower case with number and symbol stand-ins turned back into letters and
/// runs of a letter squashed: "B4DDD w0rd" reads as "bad word".
pub fn fold(s: &str) -> String {
    let mut out = String::new();
    for c in s.to_lowercase().chars() {
        let c = match c {
            '0' => 'o',
            '1' | '!' => 'i',
            '3' => 'e',
            '4' | '@' => 'a',
            '5' | '$' => 's',
            '7' => 't',
            c => c,
        };
        if out.chars().last() != Some(c) {
            out.push(c);
        }
    }
    out
}

/// One line tidied: control characters become spaces, runs of space one,
/// and it's cut to `most` letters.
pub fn tidy(text: &str, most: usize) -> String {
    let clean: String = text.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    clean.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(most).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folds_look_alikes() {
        assert_eq!(fold("B4DDD w0rd"), "bad word");
        assert_eq!(fold("$n@rk"), "snark");
    }

    #[test]
    fn masks_and_finds() {
        let w = Words::parse("grumbleweed\nsnark*  # a comment\n\n");
        assert!(!w.is_empty());
        assert_eq!(w.mask("a GRUMBLEWEED, and snarky gr8"), "a ***********, and ****** gr8");
        assert_eq!(w.mask("gr0mbleweed"), "gr0mbleweed");
        assert_eq!(w.find("Snarkiest grumb1eweed snark grumbleweed"), vec!["snark".to_string(), "grumblewed".to_string()]);
        assert!(w.find("all fine here").is_empty());
        assert!(Words::default().is_empty());
        assert!(!Words::bundled().is_empty());
    }

    #[test]
    fn tidies_a_line() {
        assert_eq!(tidy("  hello\t\tthere\n you  ", 100), "hello there you");
        assert_eq!(tidy("abcdef", 3), "abc");
        assert_eq!(tidy("\u{7}", 10), "");
    }
}
