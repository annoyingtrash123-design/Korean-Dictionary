//! Which meaning of a homograph spelling an example sentence uses (`data/sentence_meanings.tsv`), so the Sents tab can
//! place sentences it cannot place by their English (most krdict examples have none): 사과 沙果 apple vs 謝過 apology,
//! and "other" when the spelling is only part of another word or a grammar form (수도 in "할 수도 있다", 보고 in
//! "보고 싶다"), which is then not shown for that headword at all. AI-tagged; a row ships only once an independent
//! review set `review` to `approved…`. Goes into the core pack as `sentence_meanings(headword, meaning, ko)`.

use anyhow::{bail, Result};

#[derive(Debug, Clone, PartialEq)]
pub struct Tag {
    pub headword: String,
    /// the meaning's hanja (characters only), "native", or "other"
    pub meaning: String,
    pub ko: String,
    pub review: String,
}

pub fn parse(tsv: &str) -> Result<Vec<Tag>> {
    let mut out = Vec::new();
    for (i, line) in tsv.lines().enumerate().filter(|(_, l)| !l.starts_with('#') && !l.trim().is_empty()) {
        let f: Vec<&str> = line.split('\t').collect();
        if f[0] == "headword" {
            continue;
        }
        if f.len() != 4 {
            bail!("sentence_meanings.tsv line {}: {} columns, expected 4", i + 1, f.len());
        }
        let meaning = f[1].trim();
        if meaning.is_empty() || meaning == "unsure" {
            bail!("sentence_meanings.tsv line {}: meaning {:?} (unsure rows are not shipped)", i + 1, meaning);
        }
        out.push(Tag { headword: f[0].trim().into(), meaning: meaning.into(), ko: f[2].trim().into(), review: f[3].into() });
    }
    Ok(out)
}

pub fn builtin() -> Vec<Tag> {
    parse(include_str!("../data/sentence_meanings.tsv")).expect("sentence_meanings.tsv parses")
}

pub const DDL: &str = "CREATE TABLE sentence_meanings (headword TEXT NOT NULL, meaning TEXT NOT NULL, ko TEXT NOT NULL);
CREATE INDEX sentence_meanings_hw ON sentence_meanings(headword);";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shipped_tags_are_reviewed_and_well_formed() {
        let tags = builtin();
        assert!(tags.len() >= 10_000, "{}", tags.len());
        for t in &tags {
            assert!(t.review.starts_with("approved"), "{t:?}");
            assert!(!t.ko.is_empty() && !t.headword.is_empty(), "{t:?}");
            let hanja = t.meaning.chars().all(|c| ('\u{3400}'..='\u{9fff}').contains(&c) || ('\u{f900}'..='\u{faff}').contains(&c));
            assert!(t.meaning == "native" || t.meaning == "other" || hanja, "meaning {:?} in {t:?}", t.meaning);
        }
    }

    #[test]
    fn parses_and_refuses_unsure() {
        let ok = parse("headword\tkey\tsentence\treview\n사과\t謝過\t늦어서 사과를 했다.\tapproved\n").unwrap();
        assert_eq!(ok[0].meaning, "謝過");
        assert!(parse("사과\tunsure\t사과.\tapproved\n").is_err());
    }
}
