//! Search and query logic over the pack databases (see docs/SCOPE.md, "Database contract" and
//! "App behaviour"). Plain Rust over [`Conn`], so it is testable natively.

use crate::deconjugate::{deconjugate, grammar_hints};
use crate::hangul::{has_han, has_hangul, is_han, norm_headword};
use crate::sql::{Conn, Result, Row, SqlError, Val};
use serde::Serialize;
use std::collections::{HashMap, HashSet};

pub const DEFAULT_LIMIT: usize = 100;
const PREFIX_LIMIT: usize = 50;
const EXACT_LIMIT: usize = 50;

/// Which optional tables a pack contains.
#[derive(Debug, Clone, Default)]
pub struct Caps {
    pub forms: bool,
    pub hanja_words: bool,
    pub entries_fts: bool,
    pub hanja_chars: bool,
    pub sentences: bool,
    pub sentences_fts: bool,
    /// `sentence_meanings(headword, meaning, ko)`: reviewed meaning tags for homograph sentences (Sents tab).
    pub sentence_meanings: bool,
    pub grammar: bool,
    /// `entries_fts` has the short-gloss `head` column (weighted higher).
    pub fts_head: bool,
    /// `gloss_terms` (one row per normalised English gloss item, pre-scored) exists.
    pub gloss_terms: bool,
    /// Covering index `entries_hw_rank(hw_norm, rank)` exists.
    pub hw_rank: bool,
    /// `wotd(n, entry_id)` candidate list exists.
    pub wotd: bool,
    /// `hanja_words.rank` exists (covering `(ch, rank, entry_id)` index).
    pub hanja_rank: bool,
    /// `entries_hanja` index exists.
    pub hanja_idx: bool,
    /// Partial index `entries_kind` (idioms and proverbs) exists: the home page's idiom is found without a table scan.
    pub idiom_idx: bool,
    /// `entries.cho` (initial consonants of `hw_norm`) with its `(cho, rank)` index exists.
    pub cho: bool,
    /// `entries.hist` (1 = 옛말 / old word) exists, with its partial `(hist, hw_norm)` index.
    pub hist: bool,
    /// `hanja_chars.hun` / `eumhun` (훈음) exist.
    pub hanja_hun: bool,
    /// Reader library pack (`texts` + `paragraphs`, no `entries`): not a dictionary pack.
    pub texts: bool,
    /// `en_ko` (English Wiktionary translation tables) exists.
    pub en_ko: bool,
    /// `en_ko_words` (word -> multi-word `en_ko` term) exists.
    pub en_ko_words: bool,
    /// `en_rel` (Korean words reached through WordNet synonyms) exists.
    pub en_rel: bool,
    /// `curriculum` (official 표준 교육과정 word / grammar lists matched to entries) exists.
    pub curriculum: bool,
    /// `topic(entry_id, category)` (krdict's semantic categories) exists.
    pub topic: bool,
    /// `grammar_lesson` (reviewed grammar mini-lessons by entry and curriculum level) exists.
    pub grammar_lesson: bool,
    /// `seongeo_zh` (Chinese chengyu + English equivalents of 성어, by hanja) exists.
    pub seongeo_zh: bool,
    /// `writing_expr` (쓰기 expressions) and `confusable` (confusable-word groups) exist.
    pub writing_expr: bool,
    pub confusable: bool,
    /// `study_item` (the Idioms & proverbs study lists) exists.
    pub study_item: bool,
    /// `curriculum.home_ok` (precomputed Home-card eligibility) exists.
    pub curriculum_home_ok: bool,
    /// `study_item.home_ok` (precomputed idiom-card eligibility) exists.
    pub study_home_ok: bool,
}

/// An opened pack database.
pub struct PackDb {
    pub id: String,
    pub conn: Conn,
    pub caps: Caps,
}

impl PackDb {
    pub fn new(id: &str, conn: Conn) -> Result<PackDb> {
        let rows = conn.query("SELECT name FROM sqlite_master WHERE type IN ('table','view')", &[])?;
        let names: HashSet<String> = rows.iter().map(|r| r.string(0)).collect();
        if !names.contains("entries") {
            if names.contains("texts") && names.contains("paragraphs") {
                return Ok(PackDb { id: id.to_string(), conn, caps: Caps { texts: true, ..Caps::default() } });
            }
            return Err(SqlError(format!("pack '{id}' has no entries table")));
        }
        let has_index = |name: &str| {
            conn.query("SELECT 1 FROM sqlite_master WHERE type = 'index' AND name = ?1", &[name.into()])
                .map(|r| !r.is_empty())
                .unwrap_or(false)
        };
        let has_hw_rank = has_index("entries_hw_rank");
        let hanja_rank = names.contains("hanja_words")
            && conn
                .query("SELECT name FROM pragma_table_info('hanja_words')", &[])
                .map(|r| r.iter().any(|r| r.string(0) == "rank"))
                .unwrap_or(false);
        let table_has = |table: &str, col: &str| {
            conn.query(&format!("SELECT name FROM pragma_table_info('{table}')"), &[])
                .map(|r| r.iter().any(|r| r.string(0) == col))
                .unwrap_or(false)
        };
        let caps = Caps {
            texts: false,
            en_ko: names.contains("en_ko"),
            en_ko_words: names.contains("en_ko_words"),
            en_rel: names.contains("en_rel"),
            curriculum: names.contains("curriculum"),
            topic: names.contains("topic"),
            grammar_lesson: names.contains("grammar_lesson"),
            seongeo_zh: names.contains("seongeo_zh"),
            writing_expr: names.contains("writing_expr"),
            confusable: names.contains("confusable"),
            study_item: names.contains("study_item"),
            curriculum_home_ok: names.contains("curriculum") && table_has("curriculum", "home_ok"),
            study_home_ok: names.contains("study_item") && table_has("study_item", "home_ok"),
            hist: table_has("entries", "hist"),
            hanja_hun: names.contains("hanja_chars") && table_has("hanja_chars", "eumhun"),
            gloss_terms: names.contains("gloss_terms"),
            hw_rank: has_hw_rank,
            wotd: names.contains("wotd"),
            hanja_rank,
            hanja_idx: has_index("entries_hanja"),
            idiom_idx: has_index("entries_kind"),
            cho: has_index("entries_cho"),
            forms: names.contains("forms"),
            hanja_words: names.contains("hanja_words"),
            entries_fts: names.contains("entries_fts"),
            hanja_chars: names.contains("hanja_chars"),
            sentences: names.contains("sentences"),
            sentences_fts: names.contains("sentences_fts"),
            sentence_meanings: names.contains("sentence_meanings"),
            grammar: names.contains("grammar"),
            fts_head: names.contains("entries_fts")
                && conn
                    .query("SELECT name FROM pragma_table_info('entries_fts')", &[])
                    .map(|r| r.iter().any(|r| r.string(0) == "head"))
                    .unwrap_or(false),
        };
        Ok(PackDb { id: id.to_string(), conn, caps })
    }

    /// Value of `meta.<key>`, if the table and key exist.
    pub fn meta(&self, key: &str) -> Option<String> {
        self.conn
            .query("SELECT value FROM meta WHERE key = ?1", &[key.into()])
            .ok()
            .and_then(|r| r.first().and_then(|r| r.text(0)))
    }
}

// ---- output types (serialised to JS with serde-wasm-bindgen) --------------------------------

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ResultRow {
    pub source: String,
    pub id: i64,
    pub headword: String,
    pub hanja: Option<String>,
    pub pos: Option<String>,
    pub level: Option<i64>,
    pub gloss: Option<String>,
    pub kind: String,
    pub pack: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub via: Option<&'static str>,
    pub rank: i64,
    pub homonym: Option<i64>,
    pub pron: Option<String>,
    pub lang: String,
    pub hw_norm: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct HanjaChar {
    pub ch: String,
    pub readings: Option<String>,
    pub meaning_en: Option<String>,
    pub strokes: Option<i64>,
    pub radical: Option<String>,
    pub word_count: Option<i64>,
    /// Korean gloss word of the character (훈), e.g. "배울".
    pub hun: Option<String>,
    /// 훈음 ("배울 학"; several readings joined with "; ").
    pub eumhun: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct GrammarRow {
    pub id: i64,
    pub entry_id: Option<i64>,
    pub pattern: String,
    pub category: String,
    pub level: Option<i64>,
    pub summary_en: Option<String>,
    pub sort: Option<i64>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct DeconjOut {
    pub lemma: String,
    pub rule: String,
}

#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct SearchResult {
    pub mode: &'static str,
    pub rows: Vec<ResultRow>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hanja: Option<Vec<HanjaChar>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deconj: Option<Vec<DeconjOut>>,
    #[serde(rename = "grammarHints", skip_serializing_if = "Option::is_none")]
    pub grammar_hints: Option<Vec<String>>,
    /// English queries: Korean translations of the query term (Wiktionary), by pos and sense.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub translations: Option<Vec<EnKoSense>>,
    /// English queries: multi-word expressions starting with / containing the query, with Korean.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub phrases: Option<Vec<EnKoPhrase>>,
    /// English queries without a Korean gloss in some part of speech: Korean words reached
    /// through WordNet synonyms, by pos and sense.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub related: Option<Vec<EnRelSense>>,
    /// English queries: the base form actually searched ("took" -> "take"), when the query
    /// itself matched nothing.
    #[serde(rename = "enBase", skip_serializing_if = "Option::is_none")]
    pub en_base: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Entry {
    pub id: i64,
    pub headword: String,
    pub hw_norm: String,
    pub homonym: Option<i64>,
    pub hanja: Option<String>,
    pub pos: Option<String>,
    pub pron: Option<String>,
    pub source: String,
    pub lang: String,
    pub level: Option<i64>,
    pub rank: i64,
    pub kind: String,
    pub gloss: Option<String>,
    pub data: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct SentenceMeaning {
    pub ko: String,
    pub meaning: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct SentenceRow {
    pub ko: String,
    pub en: Option<String>,
    pub source: String,
}

// ---- helpers --------------------------------------------------------------------------------

const COLS: &str = "e.source, e.id, e.headword, e.hanja, e.pos, e.level, e.gloss, e.kind, e.rank, e.homonym, e.pron, e.lang, e.hw_norm";

fn opt_text(r: &Row, i: usize) -> Option<String> {
    r.text(i)
}

fn result_row(pack: &str, r: &Row, via: Option<&'static str>) -> ResultRow {
    ResultRow {
        source: r.string(0),
        id: r.int(1).unwrap_or(0),
        headword: r.string(2),
        hanja: opt_text(r, 3),
        pos: opt_text(r, 4),
        level: r.int(5),
        gloss: opt_text(r, 6),
        kind: r.string(7),
        pack: pack.to_string(),
        via,
        rank: r.int(8).unwrap_or(i64::MAX),
        homonym: r.int(9),
        pron: opt_text(r, 10),
        lang: r.string(11),
        hw_norm: r.string(12),
    }
}

fn key(r: &ResultRow) -> (String, i64) {
    (r.pack.clone(), r.id)
}

fn sort_by_rank(v: &mut [ResultRow]) {
    v.sort_by_key(|r| r.rank);
}

/// Append `rows` to `out` unless already present (by pack + id).
fn push_new(out: &mut Vec<ResultRow>, seen: &mut HashSet<(String, i64)>, rows: Vec<ResultRow>) {
    for r in rows {
        if seen.insert(key(&r)) {
            out.push(r);
        }
    }
}

/// `INDEXED BY` clause that forces the covering `(hw_norm, rank)` index (the planner would
/// otherwise happily walk `entries_rank` and probe the table for every row).
fn hw_hint(p: &PackDb) -> &'static str {
    if p.caps.hw_rank {
        "INDEXED BY entries_hw_rank"
    } else {
        ""
    }
}

/// Run an `id, rank` query on every pack; the best `limit` as (rank, pack index, id).
fn top_ids(
    packs: &[&PackDb],
    sql: &dyn Fn(&PackDb) -> String,
    params: &[Val],
    limit: usize,
) -> Result<Vec<(i64, usize, i64)>> {
    let mut c = Vec::new();
    for (pi, p) in packs.iter().enumerate() {
        for r in p.conn.query(&sql(p), params)? {
            c.push((r.int(1).unwrap_or(i64::MAX), pi, r.int(0).unwrap_or(0)));
        }
    }
    c.sort();
    c.truncate(limit);
    Ok(c)
}

/// Full result rows for (sort key, pack index, id) candidates, in candidate order.
fn rows_for(packs: &[&PackDb], cands: &[(i64, usize, i64)], via: Option<&'static str>) -> Result<Vec<ResultRow>> {
    let mut by_id: HashMap<(usize, i64), ResultRow> = HashMap::new();
    for (pi, p) in packs.iter().enumerate() {
        let ids: Vec<i64> = cands.iter().filter(|c| c.1 == pi).map(|c| c.2).collect();
        for chunk in ids.chunks(200) {
            let ph = (1..=chunk.len()).map(|i| format!("?{i}")).collect::<Vec<_>>().join(",");
            let sql = format!("SELECT {COLS} FROM entries e WHERE e.id IN ({ph})");
            let params: Vec<Val> = chunk.iter().map(|&i| Val::Int(i)).collect();
            for r in p.conn.query(&sql, &params)? {
                let row = result_row(&p.id, &r, via);
                by_id.insert((pi, row.id), row);
            }
        }
    }
    Ok(cands.iter().filter_map(|c| by_id.remove(&(c.1, c.2))).collect())
}

// ---- search ---------------------------------------------------------------------------------

/// Longest query considered (chars, after normalisation); the rest is ignored.
pub const MAX_QUERY_CHARS: usize = 100;
/// Most FTS tokens used for a text query.
pub const MAX_FTS_TOKENS: usize = 8;

fn is_compat_jamo(c: char) -> bool {
    (0x3130..=0x318F).contains(&(c as u32))
}

/// Half-width Hangul letter (U+FFA1..U+FFDC) -> compatibility jamo (NFKC would go on to the
/// conjoining jamo block, which matches nothing).
fn halfwidth_jamo(c: char) -> Option<char> {
    let u = c as u32;
    let base = match u {
        0xFFA1..=0xFFBE => 0x3131 + (u - 0xFFA1),
        0xFFC2..=0xFFC7 => 0x314F + (u - 0xFFC2),
        0xFFCA..=0xFFCF => 0x3155 + (u - 0xFFCA),
        0xFFD2..=0xFFD7 => 0x315B + (u - 0xFFD2),
        0xFFDA..=0xFFDC => 0x3161 + (u - 0xFFDA),
        _ => return None,
    };
    char::from_u32(base)
}

/// Query clean-up: NFKC (full-width Latin, half-width forms, CJK compatibility ideographs,
/// decomposed Hangul), except that compatibility jamo are kept as typed (NFKC would turn them
/// into conjoining jamo that match nothing); Latin lower-cased; at most [`MAX_QUERY_CHARS`].
pub fn normalize_query(query: &str) -> String {
    use unicode_normalization::UnicodeNormalization;
    let mut out = String::new();
    let mut run = String::new();
    let flush = |run: &mut String, out: &mut String| {
        out.extend(run.nfkc().map(|c| if c == '\u{FA11}' { '\u{5D0E}' } else { c }));
        run.clear();
    };
    for c in query.chars().take(MAX_QUERY_CHARS * 4) {
        let c = halfwidth_jamo(c).unwrap_or(c);
        if is_compat_jamo(c) {
            flush(&mut run, &mut out);
            out.push(c);
        } else {
            run.push(c);
        }
    }
    flush(&mut run, &mut out);
    // single spaces, lower-case, bounded length
    let collapsed = out.to_lowercase().split_whitespace().collect::<Vec<_>>().join(" ");
    collapsed.chars().take(MAX_QUERY_CHARS).collect::<String>().trim().to_string()
}

/// True for 2-6 initial consonants and nothing else (ㅎㄱ): a choseong query.
fn choseong_query(q: &str) -> bool {
    const CHO: &str = "ㄱㄲㄴㄷㄸㄹㅁㅂㅃㅅㅆㅇㅈㅉㅊㅋㅌㅍㅎ";
    let n = q.chars().count();
    (2..=6).contains(&n) && q.chars().all(|c| CHO.contains(c))
}

/// Search across the given (already filtered to enabled) packs.
pub fn search(packs: &[&PackDb], query: &str, limit: Option<usize>) -> Result<SearchResult> {
    let limit = limit.unwrap_or(DEFAULT_LIMIT).max(1);
    let q = normalize_query(query);
    if q.is_empty() {
        return Ok(SearchResult { mode: "english", rows: vec![], hanja: None, deconj: None, grammar_hints: None, ..Default::default() });
    }
    // the Chinese packs only take part in Han-script queries
    let (korean, han_packs) = split_han(packs);
    let packs: &[&PackDb] = &korean;
    if has_hangul(&q) {
        if choseong_query(&q) {
            if let Some(r) = search_choseong(packs, &q, limit)? {
                return Ok(r);
            }
        }
        // mixed script ("학교 school"): Hangul tokens in Hangul mode, then English for the rest
        let (ko, latin): (Vec<&str>, Vec<&str>) = q.split(' ').partition(|t| has_hangul(t));
        if !latin.is_empty() && latin.iter().any(|t| t.chars().any(char::is_alphanumeric)) {
            let mut r = search_hangul(packs, &ko.join(" "), limit)?;
            if r.rows.len() < limit {
                let en = search_english(packs, &latin.join(" "), limit)?;
                let mut seen: HashSet<(String, i64)> = r.rows.iter().map(key).collect();
                push_new(&mut r.rows, &mut seen, en.rows);
                r.rows.truncate(limit);
            }
            return Ok(r);
        }
        search_hangul(packs, &q, limit)
    } else if has_han(&q) {
        let mut r = search_hanja(packs, &q, limit)?;
        if !han_packs.is_empty() {
            let compact: String = q.chars().filter(|c| is_han(*c)).collect();
            let han_rows = search_han_packs(&han_packs, &compact, limit)?;
            if limit > han_rows.len() {
                r.rows.truncate(limit - han_rows.len());
            }
            let mut seen: HashSet<(String, i64)> = r.rows.iter().map(key).collect();
            push_new(&mut r.rows, &mut seen, han_rows);
            r.rows.truncate(limit);
        }
        Ok(r)
    } else {
        let base = enko::base_form(packs, &q)?;
        let qq = base.as_deref().unwrap_or(&q);
        let mut r = search_english(packs, qq, limit)?;
        enko::attach(packs, qq, &mut r)?;
        r.en_base = base;
        Ok(r)
    }
}

/// Initial-consonant search: headwords whose syllable initials equal `q` (needs `entries.cho`).
/// `None` when no pack has it (the query then falls through to the ordinary Hangul search).
fn search_choseong(packs: &[&PackDb], q: &str, limit: usize) -> Result<Option<SearchResult>> {
    let with: Vec<&PackDb> = packs.iter().copied().filter(|p| p.caps.cho).collect();
    if with.is_empty() {
        return Ok(None);
    }
    let sql = |_: &PackDb| format!("SELECT id, rank FROM entries WHERE cho = ?1 ORDER BY rank LIMIT {PREFIX_LIMIT}");
    let cands = top_ids(&with, &sql, &[q.into()], limit.min(PREFIX_LIMIT))?;
    let rows = rows_for(&with, &cands, Some("prefix"))?;
    Ok(Some(SearchResult { mode: "hangul", rows, hanja: None, deconj: None, grammar_hints: None, ..Default::default() }))
}

/// Steps 1-3 of the Hangul search: exact headword, listed forms, deconjugation candidates that
/// exist. `q` is already `norm_headword`-ed. Also the strict matcher behind `lookup_in_text`.
fn hangul_strict(packs: &[&PackDb], q: &str, limit: usize) -> Result<(Vec<ResultRow>, Vec<DeconjOut>)> {
    let q = q.to_string();
    let mut out: Vec<ResultRow> = Vec::new();
    let mut seen: HashSet<(String, i64)> = HashSet::new();

    // 1. exact headword (ids and ranks from the covering index, then the full rows)
    let exact_sql = |p: &PackDb| {
        format!("SELECT id, rank FROM entries {} WHERE hw_norm = ?1 ORDER BY rank LIMIT {EXACT_LIMIT}", hw_hint(p))
    };
    let cands = top_ids(packs, &exact_sql, &[q.as_str().into()], limit.max(EXACT_LIMIT))?;
    push_new(&mut out, &mut seen, rows_for(packs, &cands, Some("exact"))?);

    // 2. conjugated / variant forms listed in the pack
    let mut forms = Vec::new();
    for p in packs.iter().filter(|p| p.caps.forms) {
        let sql = format!(
            "SELECT {COLS} FROM forms f JOIN entries e ON e.id = f.entry_id WHERE f.form = ?1 ORDER BY e.rank LIMIT {EXACT_LIMIT}"
        );
        for r in p.conn.query(&sql, &[q.as_str().into()])? {
            forms.push(result_row(&p.id, &r, Some("form")));
        }
    }
    sort_by_rank(&mut forms);
    push_new(&mut out, &mut seen, forms);

    // 3. deconjugation candidates that exist in the database
    let cands = deconjugate(&q);
    let mut deconj_out: Vec<DeconjOut> = Vec::new();
    if !cands.is_empty() {
        let order: HashMap<&str, usize> = cands.iter().enumerate().map(|(i, c)| (c.lemma.as_str(), i)).collect();
        let mut found: Vec<(usize, ResultRow)> = Vec::new();
        for p in packs {
            // chunked IN lists keep us well below SQLite's variable limit
            for chunk in cands.chunks(40) {
                let ph = (1..=chunk.len()).map(|i| format!("?{i}")).collect::<Vec<_>>().join(",");
                let sql = format!("SELECT {COLS} FROM entries e WHERE e.hw_norm IN ({ph}) ORDER BY e.rank");
                let params: Vec<Val> = chunk.iter().map(|c| Val::Text(c.lemma.clone())).collect();
                for r in p.conn.query(&sql, &params)? {
                    let row = result_row(&p.id, &r, Some("deconj"));
                    let idx = order.get(row.hw_norm.as_str()).copied().unwrap_or(usize::MAX);
                    found.push((idx, row));
                }
            }
        }
        // The analysis knows nothing about the dictionary; now that the lemmas that exist are
        // known, reorder them: frequent words beat rare homographs (지어요: 짓다 over 지다), and a
        // lexicalised compound beats the split of its parts (들어가세요: 들어가다 over 들다).
        let mut best_rank: HashMap<usize, i64> = HashMap::new();
        for (i, r) in &found {
            let e = best_rank.entry(*i).or_insert(r.rank);
            *e = (*e).min(r.rank);
        }
        let stem = |i: usize| cands[i].lemma.strip_suffix('다').map(str::to_string);
        let mut score: HashMap<usize, f64> = HashMap::new();
        // frequency only separates verbs / adjectives (a noun's rank is not comparable), and only
        // relative to the most frequent one
        let log_rank = |i: usize| (best_rank[&i].max(1) as f64).log2();
        let best_cost = best_rank.keys().map(|&i| cands[i].cost).min().unwrap_or(0);
        let min_log = best_rank
            .keys()
            .filter(|&&i| stem(i).is_some() && cands[i].cost <= best_cost + 6)
            .map(|&i| log_rank(i))
            .fold(f64::MAX, f64::min);
        for &i in best_rank.keys() {
            let freq = if stem(i).is_some() { (log_rank(i) - min_log).max(0.0) } else { 0.0 };
            let mut s = f64::from(cands[i].cost) + 1.1 * freq;
            if let Some(si) = stem(i) {
                let compound = best_rank.keys().any(|&j| {
                    j != i && stem(j).is_some_and(|sj| si.chars().count() > sj.chars().count() && si.starts_with(&sj))
                });
                if compound {
                    s -= 40.0;
                }
            }
            score.insert(i, s);
        }
        let mut idxs: Vec<usize> = best_rank.keys().copied().collect();
        idxs.sort_by(|a, b| score[a].partial_cmp(&score[b]).unwrap().then(a.cmp(b)));
        let pos: HashMap<usize, usize> = idxs.iter().enumerate().map(|(p, &i)| (i, p)).collect();
        found.sort_by_key(|(i, r)| (pos[i], r.rank));
        for i in idxs {
            if let Some(c) = cands.get(i) {
                deconj_out.push(DeconjOut { lemma: c.lemma.clone(), rule: c.rule.clone() });
            }
        }
        // A rare headword that is also a clean inflection of a much more frequent word (와요 "kiln"
        // vs 오다 "to come"; only for the very common -아요/어요 form) must not push the inflected word down.
        let exact_best = out.iter().filter(|r| r.via == Some("exact")).map(|r| r.rank).min();
        let lead = found.first().filter(|(i, _)| cands[*i].rule.ends_with("polite -아요/어요")).map(|(i, r)| (cands[*i].cost, r.rank));
        let before = out.len();
        push_new(&mut out, &mut seen, found.into_iter().map(|(_, r)| r).collect());
        if let (Some(eb), Some((cost, rank))) = (exact_best, lead) {
            if cost <= 5 && rank < eb {
                let k = out.iter().take(before).filter(|r| r.via == Some("exact")).count();
                let mut tail = out.split_off(before);
                let exact: Vec<ResultRow> = out.drain(..k).collect();
                tail.extend(exact);
                tail.extend(std::mem::take(&mut out));
                out = tail;
            }
        }
    }
    Ok((out, deconj_out))
}

fn search_hangul(packs: &[&PackDb], q_raw: &str, limit: usize) -> Result<SearchResult> {
    let q = norm_headword(q_raw);
    let (mut out, deconj_out) = hangul_strict(packs, &q, limit)?;
    let mut seen: HashSet<(String, i64)> = out.iter().map(key).collect();

    // 4. prefix matches. A one-syllable query matches thousands of headwords in every pack;
    // reading them all costs hundreds of page reads, so only the core pack is scanned for it
    // (the other packs still contribute exact / form / conjugation matches above).
    let upper = format!("{q}{}", char::MAX);
    let core_only = q.chars().count() == 1 && packs.iter().any(|p| p.id == "core");
    let prefix_packs: Vec<&PackDb> = packs.iter().copied().filter(|p| !core_only || p.id == "core").collect();
    let prefix_sql = |p: &PackDb| {
        format!(
            "SELECT id, rank FROM entries {} WHERE hw_norm >= ?1 AND hw_norm < ?2 ORDER BY rank LIMIT {PREFIX_LIMIT}",
            hw_hint(p)
        )
    };
    // ids are cheap (covering index); full rows cost a page read each, so fetch only as many
    // as still fit under `limit` after dropping what the earlier steps already found.
    let cands = top_ids(&prefix_packs, &prefix_sql, &[q.as_str().into(), upper.as_str().into()], PREFIX_LIMIT)?;
    let need = limit.saturating_sub(out.len());
    let cands: Vec<_> = cands
        .into_iter()
        .filter(|c| !seen.contains(&(prefix_packs[c.1].id.clone(), c.2)))
        .take(need)
        .collect();
    push_new(&mut out, &mut seen, rows_for(&prefix_packs, &cands, Some("prefix"))?);

    out.truncate(limit);
    if out.is_empty() && q_raw.trim().contains(' ') {
        out = multiword_fallback(packs, q_raw, limit)?;
    }
    let hints = grammar_hints(&q);
    Ok(SearchResult {
        mode: "hangul",
        rows: out,
        hanja: None,
        deconj: if deconj_out.is_empty() { None } else { Some(deconj_out) },
        grammar_hints: if hints.is_empty() { None } else { Some(hints) },
        ..Default::default()
    })
}

/// Headword prefix matches (best rank first) as full rows.
fn prefix_rows(packs: &[&PackDb], prefix: &str, n: usize, via: &'static str) -> Result<Vec<ResultRow>> {
    let upper = format!("{prefix}{}", char::MAX);
    let sql = |p: &PackDb| {
        format!(
            "SELECT id, rank FROM entries {} WHERE hw_norm >= ?1 AND hw_norm < ?2 ORDER BY rank LIMIT {PREFIX_LIMIT}",
            hw_hint(p)
        )
    };
    let cands = top_ids(packs, &sql, &[prefix.into(), upper.as_str().into()], n)?;
    rows_for(packs, &cands, Some(via))
}

/// Particles a dictionary writes as optional inside an idiom: 미역국(을) 먹다, 시치미(를) 떼다.
const OPTIONAL_PARTICLES: &[&str] = &["을", "를", "이", "가", "은", "는", "의", "에"];

/// A spaced query that matched no headword: idioms and phrases written with an optional particle
/// (미역국을 먹다 = 미역국(을) 먹다), then headwords that start with the leading words (눈코 뜰 새
/// 없다 → 눈코 뜰 사이 없다), then the words of the query one by one, best match of each first.
fn multiword_fallback(packs: &[&PackDb], q_raw: &str, limit: usize) -> Result<Vec<ResultRow>> {
    let tokens: Vec<&str> = q_raw.split_whitespace().collect();
    let mut out: Vec<ResultRow> = Vec::new();
    let mut seen: HashSet<(String, i64)> = HashSet::new();
    // 1. optional-particle spellings (every combination over the first few tokens that end in one)
    let mut variants: Vec<Vec<String>> = vec![Vec::new()];
    for t in &tokens {
        let mut next = Vec::new();
        for v in &variants {
            let mut plain = v.clone();
            plain.push((*t).to_string());
            next.push(plain);
            if variants.len() < 8 {
                if let Some(p) = OPTIONAL_PARTICLES.iter().find(|p| t.ends_with(**p) && t.chars().count() > 1) {
                    let mut opt = v.clone();
                    opt.push(format!("{}({p})", t.strip_suffix(*p).unwrap_or(t)));
                    next.push(opt);
                }
            }
        }
        variants = next;
    }
    for v in variants.iter().skip(1) {
        let joined = norm_headword(&v.concat());
        push_new(&mut out, &mut seen, prefix_rows(packs, &joined, limit, "prefix")?);
    }
    // 2. headwords that start with the leading words
    if out.is_empty() {
        for k in (2..tokens.len()).rev() {
            let rows = prefix_rows(packs, &norm_headword(&tokens[..k].concat()), limit, "prefix")?;
            if !rows.is_empty() {
                push_new(&mut out, &mut seen, rows);
                break;
            }
        }
    }
    // 3. each word on its own, interleaved
    if out.is_empty() {
        let per: Vec<Vec<ResultRow>> = tokens
            .iter()
            .map(|t| hangul_strict(packs, &norm_headword(t), limit).map(|(r, _)| r))
            .collect::<Result<_>>()?;
        let mut i = 0;
        while per.iter().any(|v| i < v.len()) {
            for v in &per {
                if let Some(r) = v.get(i) {
                    push_new(&mut out, &mut seen, vec![r.clone()]);
                }
            }
            i += 1;
        }
    }
    out.truncate(limit);
    Ok(out)
}

/// FTS5 MATCH expression: every token quoted, the last one a prefix token.
pub fn fts_query(text: &str) -> Option<String> {
    let tokens: Vec<String> = text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| !t.is_empty())
        .take(MAX_FTS_TOKENS)
        .map(|t| t.to_lowercase())
        .collect();
    if tokens.is_empty() {
        return None;
    }
    let n = tokens.len();
    let parts: Vec<String> = tokens
        .iter()
        .enumerate()
        .map(|(i, t)| {
            let quoted = format!("\"{}\"", t.replace('"', "\"\""));
            if i + 1 == n {
                format!("{quoted}*")
            } else {
                quoted
            }
        })
        .collect();
    Some(parts.join(" "))
}

/// Source quality tier for English results: lower is better.
fn quality(r: &ResultRow) -> i64 {
    let src = match r.source.as_str() {
        "krdict" => 0,
        "wikt" => 1,
        "kengdic" => 3,
        _ => 2,
    };
    let kind = if matches!(r.kind.as_str(), "phrase" | "idiom" | "proverb") { 1 } else { 0 };
    src + kind
}

/// How well the entry's short glosses match the query: 0 first gloss is exactly the query,
/// 1 another gloss is, 2 a gloss starts with the query ("thank" → "thankful"), 3 other.
fn gloss_tier(gloss: Option<&str>, q: &str) -> u8 {
    let Some(g) = gloss else { return 3 };
    let mut best = 3;
    for (i, item) in g.split([';', ',']).enumerate() {
        let item = item.trim().to_lowercase();
        let item = item.strip_prefix("to ").unwrap_or(&item);
        if item == q {
            return if i == 0 { 0 } else { 1 };
        }
        if item.starts_with(q) {
            best = best.min(2);
        }
    }
    best
}

const FTS_CANDIDATES: i64 = 300;
/// Gloss matches whose rows are read so that they can be re-ranked by their actual gloss text.
const GLOSS_RERANK: usize = 160;
/// Key points per extra gloss item: an entry whose gloss is a long list is a weaker answer for
/// one of its items than an entry that means (nearly) only that.
const GLOSS_LIST_PENALTY: i64 = 1000;
/// Key points added to a query word that is the 2nd / 3rd item of the gloss (a synonym of the
/// first): this keeps a frequent word (선물: "gift; present") above rare words that merely start
/// their gloss with it.
const GLOSS_SECOND_ITEM: i64 = 100_000;
/// ... but only for words this frequent (a rank below this).
const GLOSS_SECOND_MAX_RANK: i64 = 30_000;
/// `to X` asks for a verb: others are pushed down by this.
const NOT_A_VERB: i64 = 500_000;

fn singular(w: &str) -> String {
    if let Some(t) = w.strip_suffix("ies").filter(|t| !t.is_empty()) {
        format!("{t}y")
    } else if let Some(t) = w.strip_suffix('s').filter(|t| t.len() > 2 && !t.ends_with('s')) {
        t.to_string()
    } else {
        w.to_string()
    }
}

/// Position of the query among the gloss items (singular / plural alike), and the item count.
fn gloss_position(gloss: &str, q: &str) -> (Option<usize>, usize) {
    let q = singular(q);
    let items: Vec<String> = gloss
        .split([';', ','])
        .map(|i| {
            let i = i.trim().to_lowercase();
            i.strip_prefix("to ").map(str::to_string).unwrap_or(i)
        })
        .collect();
    let pos = items.iter().position(|i| *i == q || singular(i) == q);
    // "study; studies" is one item
    let distinct: HashSet<String> = items.iter().map(|i| singular(i)).collect();
    (pos, distinct.len())
}

/// Adjust the pre-computed key of an exact gloss-term match using the entry's gloss text (the
/// pre-computed tier counts "books; … ; book" as a late match and a plural as no match).
fn rerank_gloss_key(row: &ResultRow, q: &str, old: i64, verb_wanted: bool) -> i64 {
    let Some(g) = row.gloss.as_deref() else { return old };
    let (pos, n) = gloss_position(g, q);
    // the pre-computed key is (source quality + tier) * SCORE_UNIT + score: keep source and score
    let base = old.rem_euclid(SCORE_UNIT) + quality(row) * SCORE_UNIT;
    let mut k = match pos {
        Some(0) => base,
        Some(1 | 2) if row.rank < GLOSS_SECOND_MAX_RANK => base + GLOSS_SECOND_ITEM,
        _ => return old,
    };
    k += GLOSS_LIST_PENALTY * (n.min(8) as i64 - 1);
    if verb_wanted && !row.pos.as_deref().is_some_and(|p| p.contains("verb") || p.contains("adjective")) {
        k += NOT_A_VERB;
    }
    k
}
const GLOSS_EXACT_LIMIT: i64 = 60;
const GLOSS_PREFIX_LIMIT: usize = 40;
/// Rows read (in term order) for a gloss-prefix query before ranking them in Rust.
const GLOSS_PREFIX_SCAN: i64 = 2000;
const FTS_LIMIT: i64 = 40;
/// Gloss matches at which the text-relevance (FTS) tier is skipped.
const FTS_SKIP_ABOVE: usize = 30;
const SCORE_UNIT: i64 = 10_000_000;

/// One English candidate. `group` 0 = gloss match (ordered by `key`), 1 = text relevance
/// (ordered by `score`).
struct Hit {
    group: u8,
    key: i64,
    score: f64,
    row: ResultRow,
}

fn search_english(packs: &[&PackDb], q: &str, limit: usize) -> Result<SearchResult> {
    let ql: String = q.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
    let qt: &str = match ql.strip_prefix("to ") {
        Some(rest) if !rest.trim().is_empty() => rest.trim(),
        _ => &ql,
    };
    let mut hits: HashMap<(String, i64), Hit> = HashMap::new();

    // 1. gloss tiers from `gloss_terms` (pre-scored: ORDER BY score is the final order)
    let mut tiered: Vec<(i64, usize, i64)> = Vec::new(); // (key, pack index, id)
    let mut exact_ids: HashSet<(usize, i64)> = HashSet::new();
    for (pi, p) in packs.iter().enumerate().filter(|(_, p)| p.caps.gloss_terms) {
        let mut seen_ids: HashSet<i64> = HashSet::new();
        let rows = p.conn.query(
            &format!("SELECT score, entry_id FROM gloss_terms WHERE term = ?1 ORDER BY score LIMIT {GLOSS_EXACT_LIMIT}"),
            &[qt.into()],
        )?;
        for r in rows {
            let id = r.int(1).unwrap_or(0);
            if seen_ids.insert(id) {
                tiered.push((r.int(0).unwrap_or(i64::MAX), pi, id));
                exact_ids.insert((pi, id));
            }
        }
        if qt.chars().count() >= 3 {
            let upper = format!("{qt}{}", char::MAX);
            let rows = p.conn.query(
                &format!(
                    "SELECT tier, score, entry_id FROM gloss_terms WHERE term > ?1 AND term < ?2 LIMIT {GLOSS_PREFIX_SCAN}"
                ),
                &[qt.into(), upper.as_str().into()],
            )?;
            // an item that merely starts with the query is tier 2, whatever its position
            let mut pre: HashMap<i64, i64> = HashMap::new();
            for r in rows {
                let (tier, score, id) = (r.int(0).unwrap_or(0), r.int(1).unwrap_or(i64::MAX), r.int(2).unwrap_or(0));
                if seen_ids.contains(&id) {
                    continue;
                }
                let key = score + (2 - tier) * SCORE_UNIT;
                let e = pre.entry(id).or_insert(key);
                *e = (*e).min(key);
            }
            let mut pre: Vec<(i64, i64)> = pre.into_iter().map(|(id, k)| (k, id)).collect();
            pre.sort();
            pre.truncate(GLOSS_PREFIX_LIMIT);
            tiered.extend(pre.into_iter().map(|(k, id)| (k, pi, id)));
        }
    }
    tiered.sort();
    tiered.truncate(limit.max(GLOSS_RERANK));
    let verb_wanted = ql.starts_with("to ") && ql.len() > 3;
    let pack_idx: HashMap<&str, usize> = packs.iter().enumerate().map(|(i, p)| (p.id.as_str(), i)).collect();
    for (c, row) in tiered.iter().zip(rows_for(packs, &tiered, Some("fts"))?) {
        let mut k = c.0;
        if exact_ids.contains(&(pack_idx[row.pack.as_str()], row.id)) {
            k = rerank_gloss_key(&row, qt, k, verb_wanted);
        }
        hits.insert(key(&row), Hit { group: 0, key: k, score: 0.0, row });
    }

    // 2. text relevance (definitions, stemmed forms): rowid + bm25 only, then the rows
    let mut fts: Vec<(f64, usize, i64)> = Vec::new();
    // Only when the gloss tiers left room: bm25 ordering reads a docsize row per match (random
    // page reads), and these rows rank below every gloss match anyway. A very short query
    // is left to the gloss tiers unless they found nothing.
    let want_fts = if qt.chars().count() < 3 { hits.is_empty() } else { hits.len() < FTS_SKIP_ABOVE };
    if want_fts && hits.len() < limit {
        if let Some(m) = fts_query(q) {
            // a short last token as a prefix would match a huge part of the index
            let last_len = m.trim_end_matches('*').rsplit('"').nth(1).map_or(0, |t| t.chars().count());
            let expr = if last_len >= 3 { m.clone() } else { m.trim_end_matches('*').to_string() };
            for (pi, p) in packs.iter().enumerate().filter(|(_, p)| p.caps.entries_fts && p.caps.gloss_terms) {
                let bm = if p.caps.fts_head { "bm25(entries_fts, 10.0, 1.0)" } else { "bm25(entries_fts)" };
                let sql = format!(
                    "SELECT rowid, {bm} FROM entries_fts WHERE entries_fts MATCH ?1 ORDER BY 2 LIMIT {FTS_LIMIT}"
                );
                for r in p.conn.query(&sql, &[expr.as_str().into()])? {
                    let id = r.int(0).unwrap_or(0);
                    if !hits.contains_key(&(p.id.clone(), id)) {
                        fts.push((r.real(1).unwrap_or(0.0), pi, id));
                    }
                }
            }
        }
    }
    if !fts.is_empty() {
        let cands: Vec<(i64, usize, i64)> = fts.iter().map(|c| (0, c.1, c.2)).collect();
        let score_of: HashMap<(usize, i64), f64> = fts.iter().map(|c| ((c.1, c.2), c.0)).collect();
        let pack_idx: HashMap<&str, usize> = packs.iter().enumerate().map(|(i, p)| (p.id.as_str(), i)).collect();
        for row in rows_for(packs, &cands, Some("fts"))? {
            let sc = score_of.get(&(pack_idx[row.pack.as_str()], row.id)).copied().unwrap_or(0.0);
            hits.entry(key(&row)).or_insert(Hit { group: 1, key: 0, score: sc, row });
        }
    }

    // 3. packs without `gloss_terms` (older builds): FTS candidates ranked by gloss tier in Rust
    for p in packs.iter().filter(|p| p.caps.entries_fts && !p.caps.gloss_terms) {
        english_legacy(p, q, &ql, &mut hits)?;
    }

    let mut v: Vec<Hit> = hits.into_values().collect();
    // Gloss matches: best (tier + source) first, then the most frequent word.
    // Everything else: text relevance, nudged down for weaker sources.
    v.sort_by(|a, b| {
        (a.group, a.key).cmp(&(b.group, b.key)).then_with(|| {
            if a.group == 0 {
                a.row.rank.cmp(&b.row.rank)
            } else {
                let sa = a.score * (1.0 - 0.15 * quality(&a.row) as f64);
                let sb = b.score * (1.0 - 0.15 * quality(&b.row) as f64);
                sa.partial_cmp(&sb).unwrap_or(std::cmp::Ordering::Equal).then(a.row.rank.cmp(&b.row.rank))
            }
        })
    });
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    push_new(&mut out, &mut seen, v.into_iter().map(|h| h.row).collect());
    out.truncate(limit);
    if SEARCH_FILL_HANJA {
        fill_hanja(packs, &mut out)?;
    }
    Ok(SearchResult { mode: "english", rows: out, hanja: None, deconj: None, grammar_hints: None, ..Default::default() })
}

/// Sources that record hanja for their Sino-Korean words: an entry of theirs without hanja is a
/// native word or loanword (물, 사랑, 생각), never a Sino word that lost its hanja.
const HANJA_SOURCES: &[&str] = &["krdict", "stdict", "opendict"];

/// Owner rule "if in doubt, no hanja": [`fill_hanja`] (the run-time guess that attaches hanja to English-search
/// rows of kengdic/wikt entries that carry none) is off: its guesses are never reviewed (and made forms like 뗏木다리).
pub const SEARCH_FILL_HANJA: bool = false;
// switching it back on needs the owner's decision: this stops the build until the assertion is changed with it
const _: () = assert!(!SEARCH_FILL_HANJA, "owner rule: search must not guess hanja");

/// Candidates of a part read as an inflected form (가진 → 가지다, 극의 → 극) checked against the packs.
const SUSPECT_LEMMAS: usize = 6;

/// (shared words, all words) between the row's English and what a bare hanja word means.
type EvidenceFn<'a> = dyn FnMut(&str, &HashSet<String>) -> Result<(usize, usize)> + 'a;

/// What one headword part shows.
#[derive(Debug, PartialEq)]
enum Reading {
    /// The hanja candidate with this index.
    Hanja(usize),
    /// The part as written (it reads as a native word / loanword).
    Bare,
    /// No clear winner: the row keeps no hanja at all.
    Undecided,
}

/// Choose a part's reading by English evidence. `scores[i]` is how many content words the row's
/// gloss shares with the dictionary words written with hanja candidate `i`; `native` the same for
/// a native word / loanword of that spelling, when the packs have one. A reading wins with at
/// least one shared word and at least twice as many as the runner-up. Only a lone hanja reading
/// of a `safe` part (two or more syllables, not readable as an inflected form or noun + particle)
/// needs no evidence.
fn choose_reading(scores: &[usize], native: Option<usize>, safe: bool) -> Reading {
    if scores.len() == 1 && native.is_none() && safe {
        return Reading::Hanja(0);
    }
    let mut all: Vec<(usize, Option<usize>)> = scores.iter().enumerate().map(|(i, &n)| (n, Some(i))).collect();
    all.extend(native.map(|n| (n, None)));
    all.sort_by_key(|x| std::cmp::Reverse(x.0));
    let Some(&(best, which)) = all.first() else { return Reading::Bare };
    let second = all.get(1).map_or(0, |x| x.0);
    if best == 0 || best < 2 * second {
        return Reading::Undecided;
    }
    which.map_or(Reading::Bare, Reading::Hanja)
}

/// What the packs say about the spellings of the result headwords and their parts.
#[derive(Default)]
struct Spellings {
    /// spelling -> distinct hanja as shown, with their bare characters
    hanja: HashMap<String, Vec<(String, String)>>,
    /// spelling -> English words of its native / loanword entries (in [`HANJA_SOURCES`])
    native: HashMap<String, HashSet<String>>,
    /// spellings that are a dictionary word in some pack
    known: HashSet<String>,
}

impl Spellings {
    fn read(packs: &[&PackDb], keys: &[String]) -> Result<Spellings> {
        let mut s = Spellings::default();
        for p in packs {
            for chunk in keys.chunks(40) {
                let ph = (1..=chunk.len()).map(|i| format!("?{i}")).collect::<Vec<_>>().join(",");
                let sql = format!("SELECT e.hw_norm, e.hanja, e.source, e.gloss FROM entries e WHERE e.hw_norm IN ({ph}) ORDER BY e.rank");
                let params: Vec<Val> = chunk.iter().map(|k| Val::Text(k.clone())).collect();
                for r in p.conn.query(&sql, &params)? {
                    let hw = r.string(0);
                    s.known.insert(hw.clone());
                    let shown = r.string(1);
                    let bare: String = shown.chars().filter(|&c| is_han(c)).collect();
                    if !bare.is_empty() {
                        let v = s.hanja.entry(hw).or_default();
                        if !v.iter().any(|(_, b)| *b == bare) {
                            v.push((shown, bare));
                        }
                    } else if HANJA_SOURCES.contains(&r.string(2).as_str()) {
                        let g = r.string(3);
                        let ev = s.native.entry(hw).or_default();
                        if !has_hangul(&g) {
                            ev.extend(en_words(&g));
                        }
                    }
                }
            }
        }
        Ok(s)
    }
}

/// Spellings that are a dictionary word in some pack.
fn known_spellings(packs: &[&PackDb], keys: &[String]) -> Result<HashSet<String>> {
    let mut out = HashSet::new();
    for p in packs {
        for chunk in keys.chunks(40) {
            let ph = (1..=chunk.len()).map(|i| format!("?{i}")).collect::<Vec<_>>().join(",");
            let sql = format!("SELECT DISTINCT hw_norm FROM entries WHERE hw_norm IN ({ph})");
            let params: Vec<Val> = chunk.iter().map(|k| Val::Text(k.clone())).collect();
            out.extend(p.conn.query(&sql, &params)?.iter().map(|r| r.string(0)));
        }
    }
    Ok(out)
}

/// Hanja for English results: kengdic rows carry none, while 표준/우리말샘/krdict have it for
/// the same words. Each space-separated part of the headword (선물 가게 → 선물 + 가게), or the
/// whole phrase when the packs know it, takes the hanja the packs give that spelling. A wrong
/// hanja is worse than none (audited by hand on ~140 real queries), so:
/// * a part takes a hanja without English evidence only when it is the only reading of a word of
///   3+ syllables that cannot be an inflected form or noun + particle (도서관학 → 圖書館學);
/// * otherwise (선물: 膳物 "gift" / 先物 "futures"; 배: native "pear, ship" / 倍 / 杯…) the row's
///   English must point clearly at one reading ([`choose_reading`]), or the row is left without;
/// * in a phrase, a word must not mean something else (환경 보호국 "agency" is not 保護國), and a
///   compound must not imply a reading of its first two syllables the English rejects (사례사
///   "case history" is not 謝禮辭);
/// * every part must be a dictionary word (선물로 leaves the row as it is), and rows of
///   dictionaries that record hanja ([`HANJA_SOURCES`]) are never filled: they are native words.
fn fill_hanja(packs: &[&PackDb], rows: &mut [ResultRow]) -> Result<()> {
    let wants = |r: &ResultRow| !r.hanja.as_deref().is_some_and(|h| !h.is_empty()) && !HANJA_SOURCES.contains(&r.source.as_str());
    let split = |r: &ResultRow| -> Vec<String> { r.headword.split_whitespace().map(norm_headword).collect() };
    let mut keys: Vec<String> = rows
        .iter()
        .filter(|r| wants(r))
        .flat_map(|r| {
            let mut v = split(r);
            v.push(r.hw_norm.clone()); // the whole phrase first: 선물 계약 → 先物契約
            v
        })
        .collect();
    // the first two syllables of longer words, to check the reading a compound implies (below)
    let heads: Vec<String> = keys.iter().filter(|k| k.chars().count() >= 3).map(|k| k.chars().take(2).collect()).collect();
    keys.extend(heads);
    keys.sort();
    keys.dedup();
    if keys.is_empty() {
        return Ok(());
    }
    let sp = Spellings::read(packs, &keys)?;

    // Spellings with hanja that may instead be an inflected form or noun + particle of another
    // dictionary word: 가진 (가지다), 친한 (친하다), 극의 (극 + 의), 전화로 (전화 + 로).
    // (lemmas ending in 다 from an adnominal ending; other lemmas that are a prefix of the spelling)
    let mut lemmas: HashMap<String, (Vec<String>, Vec<String>)> = HashMap::new();
    for k in sp.hanja.keys() {
        let adnominal = k.chars().last().and_then(crate::hangul::final_of).is_some_and(|f| f == 'ㄴ' || f == 'ㄹ');
        let (mut verbs, mut stems) = (Vec::new(), Vec::new());
        for c in deconjugate(k).into_iter().take(SUSPECT_LEMMAS) {
            if c.lemma == *k || k.ends_with('다') {
                continue;
            }
            if c.lemma.ends_with('다') {
                if adnominal && c.rule.starts_with("adnominal") {
                    verbs.push(c.lemma);
                }
            } else if k.starts_with(&c.lemma) {
                stems.push(c.lemma);
            }
        }
        lemmas.insert(k.clone(), (verbs, stems));
    }
    let mut lemma_keys: Vec<String> = lemmas.values().flat_map(|(v, s)| v.iter().chain(s)).cloned().collect();
    lemma_keys.sort();
    lemma_keys.dedup();
    let lemma_known = known_spellings(packs, &lemma_keys)?;
    // Whether a lone hanja reading of `p` may be taken without evidence. Two-syllable Sino words
    // have many homographs, of which the packs may list only an unrelated one (마두 "horsepox" is
    // 馬痘, the packs only have 馬頭): they always need evidence. A whole one-word headword written
    // fully in hanja (가계도 家系圖, 진주만 眞珠灣) is a word, not noun + particle.
    let safe = |p: &str, whole_word: bool| {
        let syl = p.chars().count();
        let Some((verbs, stems)) = lemmas.get(p) else { return false };
        let full = sp.hanja[p].iter().all(|(_, b)| b.chars().count() == syl);
        syl >= 3
            && !verbs.iter().any(|l| lemma_known.contains(l))
            && (whole_word && full || !stems.iter().any(|l| lemma_known.contains(l)))
    };

    // bare hanja -> English words of the dictionary words written with it (computed on demand)
    let mut evidence: HashMap<String, HashSet<String>> = HashMap::new();
    // (shared words, all words)
    let mut ev = |bare: &str, words: &HashSet<String>| -> Result<(usize, usize)> {
        if !evidence.contains_key(bare) {
            evidence.insert(bare.to_string(), hanja_english(packs, bare)?);
        }
        Ok((evidence[bare].intersection(words).count(), evidence[bare].len()))
    };
    // The reading of spelling `p` that the English `words` point at (see `choose_reading`).
    let read = |p: &str, words: &HashSet<String>, safe: bool, ev: &mut EvidenceFn| -> Result<Reading> {
        let cands = &sp.hanja[p];
        let native = sp.native.get(p).map(|e| e.intersection(words).count());
        if cands.len() == 1 && native.is_none() && safe {
            return Ok(Reading::Hanja(0));
        }
        let mut scores = Vec::with_capacity(cands.len());
        for (_, bare) in cands {
            scores.push(ev(bare, words)?.0);
        }
        Ok(choose_reading(&scores, native, safe))
    };

    for r in rows.iter_mut().filter(|r| wants(r)) {
        let (ps, shown): (Vec<String>, Vec<&str>) = if sp.hanja.contains_key(&r.hw_norm) {
            (vec![r.hw_norm.clone()], vec![r.headword.as_str()])
        } else {
            (split(r), r.headword.split_whitespace().collect())
        };
        if !ps.iter().all(|p| sp.known.contains(p)) || !ps.iter().any(|p| sp.hanja.contains_key(p)) {
            continue;
        }
        let words = en_words(r.gloss.as_deref().unwrap_or(""));
        let whole_word = ps.len() == 1 && !r.headword.trim().contains(char::is_whitespace);
        let mut out: Vec<String> = Vec::new();
        let mut filled = false;
        let mut decided = true;
        for (p, shown) in ps.iter().zip(shown) {
            if !sp.hanja.contains_key(p) {
                out.push(shown.to_string());
                continue;
            }
            match read(p, &words, safe(p, whole_word), &mut ev)? {
                Reading::Hanja(i) => {
                    let (h, bare) = &sp.hanja[p][i];
                    // In a phrase, a word taken on its own must not mean something else: what the
                    // packs' words written 保護國 mean ("protected state") shares nothing with
                    // 환경 보호국 "Environmental Protection Agency" (保護局).
                    if ps.len() > 1 {
                        let (shared, all) = ev(bare, &words)?;
                        if shared == 0 && all > 0 {
                            decided = false;
                            break;
                        }
                    }
                    // A compound's hanja implies a reading of its first two syllables: when the
                    // English points at another one (사례사 "case history": 事例, not 謝禮辭), the
                    // compound is a different word.
                    let syl: Vec<char> = p.chars().collect();
                    let han: Vec<char> = bare.chars().collect();
                    if syl.len() >= 3 && han.len() == syl.len() {
                        let head: String = syl[..2].iter().collect();
                        let head_han: String = han[..2].iter().collect();
                        let other = sp.hanja.contains_key(&head)
                            && match read(&head, &words, false, &mut ev)? {
                                Reading::Hanja(j) => sp.hanja[&head][j].1 != head_han,
                                Reading::Bare => true,
                                Reading::Undecided => false,
                            };
                        if other {
                            decided = false;
                            break;
                        }
                    }
                    out.push(h.clone());
                    filled = true;
                }
                Reading::Bare => out.push(shown.to_string()),
                Reading::Undecided => {
                    decided = false;
                    break;
                }
            }
        }
        if decided && filled {
            r.hanja = Some(out.join(" "));
        }
    }
    Ok(())
}

/// Lower-cased content words of an English gloss. Function words and very general words
/// ("make", "thing", "state"…) are left out: they appear in the glosses of unrelated words and
/// would otherwise decide which hanja a word gets.
fn en_words(s: &str) -> HashSet<String> {
    const STOP: &[&str] = &[
        "a", "an", "the", "of", "to", "and", "or", "in", "on", "for", "with", "be", "by", "as", "at", "one", "s", "sth", "sb",
        "someone", "something", "somebody", "it", "its", "is", "are", "not", "no", "from", "into", "up", "out", "off", "about",
        "that", "this", "which", "who", "what", "etc", "e", "g", "i", "ie", "eg", "very", "much", "more", "most", "other",
        "get", "make", "do", "have", "take", "give", "go", "come", "put", "set", "let", "keep", "become", "being", "use", "used",
        "thing", "person", "people", "man", "state", "act", "action", "way", "kind", "sort", "type", "part", "form", "place",
        "time", "matter", "fact", "having", "making", "doing", "one's", "oneself", "certain",
        "general", "good", "bad", "great", "small", "large", "big", "new", "old",
    ];
    s.split(|c: char| !c.is_ascii_alphabetic())
        .map(str::to_ascii_lowercase)
        .filter(|w| w.len() > 1 && !STOP.contains(&w.as_str()))
        .map(|w| w.strip_suffix('s').filter(|t| t.len() > 2).map(str::to_string).unwrap_or(w))
        .filter(|w| !STOP.contains(&w.as_str()))
        .collect()
}

/// English words from the glosses of dictionary words written with these hanja (先物 → 先物契約
/// "forward exchange contracts", 先物去來 "forward trading"…): what this hanja word means.
fn hanja_english(packs: &[&PackDb], bare: &str) -> Result<HashSet<String>> {
    let mut out = HashSet::new();
    let hi = format!("{bare}\u{10FFFF}");
    for p in packs {
        let sql = "SELECT e.gloss FROM entries e WHERE e.hanja >= ?1 AND e.hanja < ?2 AND e.gloss IS NOT NULL ORDER BY e.rank LIMIT 40";
        for r in p.conn.query(sql, &[bare.into(), hi.as_str().into()])? {
            let g = r.string(0);
            if !has_hangul(&g) {
                out.extend(en_words(&g));
            }
        }
    }
    Ok(out)
}

/// The original English search for one pack without `gloss_terms`.
fn english_legacy(p: &PackDb, q: &str, ql: &str, hits: &mut HashMap<(String, i64), Hit>) -> Result<()> {
    let Some(m) = fts_query(q) else { return Ok(()) };
    let bm = if p.caps.fts_head { "bm25(entries_fts, 10.0, 1.0)" } else { "bm25(entries_fts)" };
    // The exact-token query keeps short common words ("go") from being crowded out
    // by the prefix query's many matches ("good", "gold", …).
    let exact = m.trim_end_matches('*').to_string();
    // (match expression, order): the gloss-only query is ordered by word frequency so
    // common words with many glosses (가다: "go; travel; head for; …") are never cut off.
    let mut exprs = vec![(exact.clone(), "sc, e.rank"), (m.clone(), "sc, e.rank")];
    if p.caps.fts_head {
        exprs.insert(0, (format!("head : ({exact})"), "e.rank"));
    }
    for (expr, order) in exprs {
        let sql = format!(
            "SELECT {COLS}, {bm} AS sc FROM entries_fts JOIN entries e ON e.id = entries_fts.rowid \
             WHERE entries_fts MATCH ?1 ORDER BY {order} LIMIT ?2"
        );
        for r in p.conn.query(&sql, &[expr.as_str().into(), FTS_CANDIDATES.into()])? {
            let score = r.real(13).unwrap_or(0.0);
            let row = result_row(&p.id, &r, Some("fts"));
            let mut tier = gloss_tier(row.gloss.as_deref(), ql);
            let qt = ql.strip_prefix("to ").map(str::trim).filter(|t| !t.is_empty()).unwrap_or(ql);
            if tier == 3 {
                // a plural / singular match is an exact one (the modern packs rerank these the same way)
                if let (Some(pos), _) = row.gloss.as_deref().map_or((None, 0), |g| gloss_position(g, qt)) {
                    tier = u8::from(pos > 0);
                }
            }
            let hit = if tier < 3 {
                let mut k = (tier as i64 + quality(&row)) * SCORE_UNIT + row.rank.clamp(0, SCORE_UNIT - 1);
                if tier < 2 {
                    k = rerank_gloss_key(&row, qt, k, qt.len() < ql.len());
                }
                Hit { group: 0, key: k, score, row }
            } else {
                Hit { group: 1, key: 0, score, row }
            };
            hits.entry(key(&hit.row)).or_insert(hit);
        }
    }
    Ok(())
}

fn search_hanja(packs: &[&PackDb], q: &str, limit: usize) -> Result<SearchResult> {
    let compact: String = q.chars().filter(|c| is_han(*c)).collect();
    let mut chars: Vec<char> = Vec::new();
    for c in compact.chars() {
        if !chars.contains(&c) {
            chars.push(c);
        }
    }
    chars.truncate(12);
    let mut cards = Vec::new();
    for c in &chars {
        if let Some(h) = hanja_char(packs, &c.to_string())? {
            cards.push(h);
        }
    }
    let mut out: Vec<ResultRow> = Vec::new();
    let mut seen: HashSet<(String, i64)> = HashSet::new();
    let n_chars = compact.chars().count();
    if n_chars >= 2 {
        // whole-word hanja: exact, then prefix, then contained
        let upper = format!("{compact}{}", char::MAX);
        let rare = rarest_char(packs, &compact)?;
        for step in 0..3 {
            if step > 0 && out.len() >= PREFIX_LIMIT {
                break;
            }
            let mut rows = Vec::new();
            for p in packs {
                let (sql, params): (String, Vec<Val>) = match step {
                    0 => (
                        format!("SELECT {COLS} FROM entries e WHERE e.hanja = ?1 ORDER BY e.rank LIMIT {PREFIX_LIMIT}"),
                        vec![compact.as_str().into()],
                    ),
                    1 if p.caps.hanja_idx => (
                        format!(
                            "SELECT {COLS} FROM entries e WHERE e.hanja >= ?1 AND e.hanja < ?2 ORDER BY e.rank LIMIT {PREFIX_LIMIT}"
                        ),
                        vec![compact.as_str().into(), upper.as_str().into()],
                    ),
                    1 => (
                        format!("SELECT {COLS} FROM entries e WHERE e.hanja LIKE ?1 ORDER BY e.rank LIMIT {PREFIX_LIMIT}"),
                        vec![format!("{compact}%").into()],
                    ),
                    // contained: walk the rarest character's words in rank order (index-driven)
                    _ if p.caps.hanja_words => (
                        format!(
                            "SELECT {COLS} FROM hanja_words h JOIN entries e ON e.id = h.entry_id \
                             WHERE h.ch = ?1 AND instr(e.hanja, ?2) > 0 ORDER BY h.rank, h.entry_id LIMIT {PREFIX_LIMIT}"
                        ),
                        vec![rare.as_str().into(), compact.as_str().into()],
                    ),
                    _ => (
                        format!("SELECT {COLS} FROM entries e WHERE instr(e.hanja, ?1) > 0 ORDER BY e.rank LIMIT {PREFIX_LIMIT}"),
                        vec![compact.as_str().into()],
                    ),
                };
                // `hanja_rank` packs only: the join above orders by h.rank
                let sql = if step == 2 && p.caps.hanja_words && !p.caps.hanja_rank {
                    sql.replace("h.rank, h.entry_id", "e.rank, e.id")
                } else {
                    sql
                };
                for r in p.conn.query(&sql, &params)? {
                    rows.push(result_row(&p.id, &r, Some("hanja")));
                }
            }
            sort_by_rank(&mut rows);
            push_new(&mut out, &mut seen, rows);
        }
    }
    if let Some(first) = chars.first() {
        if n_chars == 1 {
            let rows = words_with_hanja(packs, &first.to_string(), limit, 0)?;
            push_new(&mut out, &mut seen, rows);
        }
    }
    out.truncate(limit);
    Ok(SearchResult {
        mode: "hanja",
        rows: out,
        hanja: if cards.is_empty() { None } else { Some(cards) },
        deconj: None,
        grammar_hints: None,
        ..Default::default()
    })
}

/// The character of `compact` with the fewest words (cheapest to walk), the first one when unknown.
fn rarest_char(packs: &[&PackDb], compact: &str) -> Result<String> {
    let mut best: Option<(i64, char)> = None;
    for c in compact.chars() {
        let mut n = None;
        for p in packs.iter().filter(|p| p.caps.hanja_chars) {
            if let Some(r) = p.conn.query("SELECT word_count FROM hanja_chars WHERE ch = ?1", &[c.to_string().into()])?.first() {
                n = r.int(0);
                break;
            }
        }
        let n = n.unwrap_or(i64::MAX);
        if best.is_none_or(|(b, _)| n < b) {
            best = Some((n, c));
        }
    }
    Ok(best.map(|b| b.1).or_else(|| compact.chars().next()).unwrap_or(' ').to_string())
}

/// Optional Chinese packs (`cedict`, `zhwikt`): headword = traditional hanzi, `forms` = simplified.
pub const HAN_PACKS: [&str; 2] = ["cedict", "zhwikt"];

/// (Korean-side packs, Chinese packs) of a pack selection, order kept.
pub fn split_han<'a>(packs: &[&'a PackDb]) -> (Vec<&'a PackDb>, Vec<&'a PackDb>) {
    packs.iter().copied().partition(|p| !HAN_PACKS.contains(&p.id.as_str()))
}

/// Which column of `entries` / `forms` a key lookup compares.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum KeyCol {
    /// `entries.hw_norm`
    Headword,
    /// `entries.hanja` (Korean packs)
    Hanja,
    /// `forms.form` (simplified hanzi in the Chinese packs)
    Form,
}

/// Rows whose key column equals one of `keys`: `(matched key, row)` in rank order per pack.
pub(crate) fn rows_by_keys(
    packs: &[&PackDb],
    col: KeyCol,
    keys: &[String],
    via: Option<&'static str>,
) -> Result<Vec<(String, ResultRow)>> {
    let mut out = Vec::new();
    for p in packs {
        if col == KeyCol::Form && !p.caps.forms {
            continue;
        }
        for chunk in keys.chunks(40) {
            let ph = (1..=chunk.len()).map(|i| format!("?{i}")).collect::<Vec<_>>().join(",");
            let sql = match col {
                KeyCol::Headword => format!("SELECT {COLS}, e.hw_norm FROM entries e WHERE e.hw_norm IN ({ph}) ORDER BY e.rank"),
                KeyCol::Hanja => format!("SELECT {COLS}, e.hanja FROM entries e WHERE e.hanja IN ({ph}) ORDER BY e.rank"),
                KeyCol::Form => format!(
                    "SELECT {COLS}, f.form FROM forms f JOIN entries e ON e.id = f.entry_id WHERE f.form IN ({ph}) ORDER BY e.rank"
                ),
            };
            let params: Vec<Val> = chunk.iter().map(|k| Val::Text(k.clone())).collect();
            for r in p.conn.query(&sql, &params)? {
                out.push((r.string(13), result_row(&p.id, &r, via)));
            }
        }
    }
    Ok(out)
}

/// Han-script search in the Chinese packs: exact headword, simplified form (via `forms`), the
/// longest proper prefix of the run when the whole run is unknown, then words starting with it.
/// All rows carry `via: 'hanja'`.
fn search_han_packs(han: &[&PackDb], compact: &str, limit: usize) -> Result<Vec<ResultRow>> {
    let chars: Vec<char> = compact.chars().take(12).collect();
    if chars.is_empty() {
        return Ok(vec![]);
    }
    let whole: String = chars.iter().collect();
    let mut out: Vec<ResultRow> = Vec::new();
    let mut seen: HashSet<(String, i64)> = HashSet::new();
    let mut keyed = rows_by_keys(han, KeyCol::Headword, std::slice::from_ref(&whole), Some("hanja"))?;
    keyed.extend(rows_by_keys(han, KeyCol::Form, std::slice::from_ref(&whole), Some("hanja"))?);
    push_new(&mut out, &mut seen, keyed.into_iter().map(|(_, r)| r).collect());
    if out.is_empty() && chars.len() > 1 {
        // longest proper prefix that is a headword or a simplified form
        let prefixes: Vec<String> = (1..chars.len()).rev().map(|n| chars[..n].iter().collect()).collect();
        let mut hits = rows_by_keys(han, KeyCol::Headword, &prefixes, Some("hanja"))?;
        hits.extend(rows_by_keys(han, KeyCol::Form, &prefixes, Some("hanja"))?);
        if let Some(best) = hits.iter().map(|(k, _)| k.chars().count()).max() {
            let rows: Vec<ResultRow> = hits.into_iter().filter(|(k, _)| k.chars().count() == best).map(|(_, r)| r).collect();
            push_new(&mut out, &mut seen, rows);
        }
    }
    // entries that start with the query (学 -> 学校 ...), best first
    let upper = format!("{whole}{}", char::MAX);
    let mut ext: Vec<ResultRow> = Vec::new();
    for p in han {
        let sql = format!(
            "SELECT {COLS} FROM entries e WHERE e.hw_norm > ?1 AND e.hw_norm < ?2 ORDER BY e.rank LIMIT {}",
            PREFIX_LIMIT / 2
        );
        for r in p.conn.query(&sql, &[whole.as_str().into(), upper.as_str().into()])? {
            ext.push(result_row(&p.id, &r, Some("hanja")));
        }
    }
    sort_by_rank(&mut ext);
    push_new(&mut out, &mut seen, ext);
    out.truncate(limit);
    Ok(out)
}

// ---- entry lookups --------------------------------------------------------------------------

fn entry_from(r: &Row, o: usize) -> Entry {
    let data_text = r.string(o + 13);
    let data = serde_json::from_str(&data_text).unwrap_or(serde_json::json!({ "senses": [] }));
    Entry {
        id: r.int(o).unwrap_or(0),
        headword: r.string(o + 1),
        hw_norm: r.string(o + 2),
        homonym: r.int(o + 3),
        hanja: r.text(o + 4),
        pos: r.text(o + 5),
        pron: r.text(o + 6),
        source: r.string(o + 7),
        lang: r.string(o + 8),
        level: r.int(o + 9),
        rank: r.int(o + 10).unwrap_or(i64::MAX),
        kind: r.string(o + 11),
        gloss: r.text(o + 12),
        data,
    }
}

const ENTRY_COLS: &str =
    "e.id, e.headword, e.hw_norm, e.homonym, e.hanja, e.pos, e.pron, e.source, e.lang, e.level, e.rank, e.kind, e.gloss, e.data";

/// All entries whose normalised headword equals `hw` (every enabled pack).
pub fn entries_by_headword(packs: &[&PackDb], hw: &str) -> Result<Vec<Entry>> {
    let n = norm_headword(hw.trim());
    if n.is_empty() {
        return Ok(vec![]);
    }
    let mut out = Vec::new();
    for p in packs {
        let sql = format!("SELECT {ENTRY_COLS} FROM entries e WHERE e.hw_norm = ?1 ORDER BY e.rank, e.homonym, e.id");
        for r in p.conn.query(&sql, &[n.as_str().into()])? {
            out.push(entry_from(&r, 0));
        }
    }
    out.sort_by_key(|e| e.rank);
    Ok(out)
}

/// One entry by (source, id).
pub fn entry(packs: &[&PackDb], source: &str, id: i64) -> Result<Option<Entry>> {
    for p in packs {
        let sql = format!("SELECT {ENTRY_COLS} FROM entries e WHERE e.source = ?1 AND e.id = ?2");
        if let Some(r) = p.conn.query(&sql, &[source.into(), id.into()])?.first() {
            return Ok(Some(entry_from(r, 0)));
        }
    }
    Ok(None)
}

pub fn hanja_char(packs: &[&PackDb], ch: &str) -> Result<Option<HanjaChar>> {
    let ch: String = ch.chars().take(1).collect();
    if ch.is_empty() {
        return Ok(None);
    }
    for p in packs.iter().filter(|p| p.caps.hanja_chars) {
        let sql = if p.caps.hanja_hun {
            "SELECT ch, readings, meaning_en, strokes, radical, word_count, hun, eumhun FROM hanja_chars WHERE ch = ?1"
        } else {
            "SELECT ch, readings, meaning_en, strokes, radical, word_count, NULL, NULL FROM hanja_chars WHERE ch = ?1"
        };
        if let Some(r) = p.conn.query(sql, &[ch.as_str().into()])?.first() {
            return Ok(Some(HanjaChar {
                ch: r.string(0),
                readings: r.text(1),
                meaning_en: r.text(2),
                strokes: r.int(3),
                radical: r.text(4),
                word_count: r.int(5),
                hun: r.text(6),
                eumhun: r.text(7),
            }));
        }
    }
    Ok(None)
}

/// Words with the same meaning as an entry: other single words of the same part of speech whose
/// first English gloss is the entry's first gloss item (똥 "feces" -> 변, 대변, 인분); the second
/// item is tried only when the first finds nothing (a later item is often another sense: 먹다
/// "eat; have"). Entries without an English gloss (Korean-Korean packs) get none.
pub fn similar_words(packs: &[&PackDb], source: &str, id: i64, limit: usize) -> Result<Vec<ResultRow>> {
    let Some(e) = entry(packs, source, id)? else { return Ok(vec![]) };
    let terms: Vec<String> = e
        .gloss
        .as_deref()
        .unwrap_or("")
        .split([';', ','])
        .map(|t| {
            let t = t.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
            t.strip_prefix("to ").map(str::to_string).unwrap_or(t)
        })
        .filter(|t| !t.is_empty() && t.chars().count() <= 40)
        .take(2)
        .collect();
    let pack_idx: HashMap<&str, usize> = packs.iter().enumerate().map(|(i, p)| (p.id.as_str(), i)).collect();
    for t in &terms {
        let mut cands: Vec<(i64, usize, i64)> = Vec::new();
        for (pi, p) in packs.iter().enumerate().filter(|(_, p)| p.caps.gloss_terms) {
            for r in p.conn.query("SELECT score, entry_id FROM gloss_terms WHERE term = ?1 AND tier = 0 ORDER BY score LIMIT 40", &[t.as_str().into()])? {
                cands.push((r.int(0).unwrap_or(i64::MAX), pi, r.int(1).unwrap_or(0)));
            }
        }
        let order: HashMap<(usize, i64), i64> = cands.iter().map(|c| ((c.1, c.2), c.0)).collect();
        let mut rows: Vec<ResultRow> = rows_for(packs, &cands, Some("similar"))?
            .into_iter()
            .filter(|r| r.kind == "word" && r.hw_norm != e.hw_norm && (e.pos.is_none() || r.pos == e.pos))
            .collect();
        rows.sort_by_key(|r| order.get(&(pack_idx[r.pack.as_str()], r.id)).copied().unwrap_or(i64::MAX));
        let mut seen = HashSet::new();
        rows.retain(|r| seen.insert(r.hw_norm.clone()));
        if !rows.is_empty() {
            rows.truncate(limit);
            return Ok(rows);
        }
    }
    Ok(vec![])
}

/// Entries containing the hanja character, most important first.
pub fn words_with_hanja(packs: &[&PackDb], ch: &str, limit: usize, offset: usize) -> Result<Vec<ResultRow>> {
    let ch: String = ch.chars().take(1).collect();
    if ch.is_empty() {
        return Ok(vec![]);
    }
    let want = limit + offset;
    let hp: Vec<&PackDb> = packs.iter().copied().filter(|p| p.caps.hanja_words).collect();
    // ids and ranks from the covering index of every pack, then only the best rows
    let sql = |p: &PackDb| {
        if p.caps.hanja_rank {
            format!("SELECT entry_id, rank FROM hanja_words WHERE ch = ?1 ORDER BY rank, entry_id LIMIT {want}")
        } else {
            format!(
                "SELECT h.entry_id, e.rank FROM hanja_words h JOIN entries e ON e.id = h.entry_id \
                 WHERE h.ch = ?1 ORDER BY e.rank, e.id LIMIT {want}"
            )
        }
    };
    let cands = top_ids(&hp, &sql, &[ch.as_str().into()], want)?;
    let rows = rows_for(&hp, &cands, Some("hanja"))?;
    Ok(rows.into_iter().skip(offset).take(limit).collect())
}

/// Example sentences containing `text`, translated ones first. Uses the trigram FTS index (needs >= 3 characters)
/// and falls back to LIKE for shorter input.
pub fn sentences(packs: &[&PackDb], text: &str, limit: usize) -> Result<Vec<SentenceRow>> {
    let t: String = text.trim().chars().take(MAX_QUERY_CHARS).collect();
    let t = t.as_str();
    if t.is_empty() || limit == 0 {
        return Ok(vec![]);
    }
    let mut out: Vec<SentenceRow> = Vec::new();
    for p in packs.iter().filter(|p| p.caps.sentences) {
        let rows = if t.chars().count() >= 3 && p.caps.sentences_fts {
            let m = format!("\"{}\"", t.replace('"', "\"\""));
            p.conn.query(
                "SELECT s.ko, s.en, s.source FROM sentences_fts f JOIN sentences s ON s.id = f.rowid \
                 WHERE sentences_fts MATCH ?1 ORDER BY (s.en IS NULL), (s.source IS NOT 'hanppuri'), length(s.ko), s.id LIMIT ?2",
                &[m.as_str().into(), (limit as i64).into()],
            )?
        } else {
            let esc = t.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_");
            p.conn.query(
                "SELECT ko, en, source FROM sentences WHERE ko LIKE ?1 ESCAPE '\\' ORDER BY (en IS NULL), (source IS NOT 'hanppuri'), length(ko), id LIMIT ?2",
                &[format!("%{esc}%").into(), (limit as i64).into()],
            )?
        };
        for r in rows {
            out.push(SentenceRow { ko: r.string(0), en: r.text(1), source: r.string(2) });
        }
    }
    // translated sentences first; among them the reviewed sentences written for one meaning (hanppuri: 선물 先物's
    // futures sentence) ahead of the corpus, which for a common spelling would fill the limit with another meaning's
    // short sentences; then the shortest
    out.sort_by_key(|s| (s.en.is_none(), s.source != "hanppuri", s.ko.chars().count()));
    out.truncate(limit);
    Ok(out)
}

/// Reviewed meaning tags of `headword`'s sentences: (sentence, meaning), meaning = the hanja of that meaning,
/// "native", or "other" (the spelling is only part of another word there). Empty for packs without the table.
pub fn sentence_meanings(packs: &[&PackDb], headword: &str) -> Result<Vec<SentenceMeaning>> {
    let mut out = Vec::new();
    for p in packs.iter().filter(|p| p.caps.sentence_meanings) {
        for r in p.conn.query("SELECT ko, meaning FROM sentence_meanings WHERE headword = ?1", &[headword.into()])? {
            out.push(SentenceMeaning { ko: r.string(0), meaning: r.string(1) });
        }
    }
    Ok(out)
}

pub fn grammar_list(packs: &[&PackDb]) -> Result<Vec<GrammarRow>> {
    let mut out = Vec::new();
    for p in packs.iter().filter(|p| p.caps.grammar) {
        let rows = p.conn.query(
            "SELECT id, entry_id, pattern, category, level, summary_en, sort FROM grammar ORDER BY sort, id",
            &[],
        )?;
        for r in rows {
            out.push(GrammarRow {
                id: r.int(0).unwrap_or(0),
                entry_id: r.int(1),
                pattern: r.string(2),
                category: r.string(3),
                level: r.int(4),
                summary_en: r.text(5),
                sort: r.int(6),
            });
        }
    }
    Ok(out)
}

// ---- word of the day ------------------------------------------------------------------------

/// Days since 1970-01-01 for "YYYY-MM-DD" (proleptic Gregorian).
fn days_from_date(date: &str) -> Option<i64> {
    let mut it = date.trim().split('-');
    let y: i64 = it.next()?.parse().ok()?;
    let m: i64 = it.next()?.parse().ok()?;
    let d: i64 = it.next()?.split(|c: char| !c.is_ascii_digit()).next()?.parse().ok()?;
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    let y = if m <= 2 { y - 1 } else { y };
    let era = (if y >= 0 { y } else { y - 399 }) / 400;
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some(era * 146097 + doe - 719468)
}

pub(crate) fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = x;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// Deterministic pick among krdict level 1-2 word entries for the given date ("YYYY-MM-DD").
pub fn word_of_day(packs: &[&PackDb], date: &str) -> Result<Option<ResultRow>> {
    let seed = match days_from_date(date) {
        Some(d) => d as u64,
        None => date.bytes().fold(1469598103934665603u64, |h, b| (h ^ b as u64).wrapping_mul(1099511628211)),
    };
    for p in packs {
        if p.caps.wotd {
            // precomputed candidate list (n = 0..N-1 in id order): two point lookups
            let n = p
                .conn
                .query("SELECT count(*) FROM wotd", &[])?
                .first()
                .and_then(|r| r.int(0))
                .unwrap_or(0);
            if n <= 0 {
                continue;
            }
            let idx = (splitmix64(seed) % n as u64) as i64;
            let sql = format!("SELECT {COLS} FROM wotd w JOIN entries e ON e.id = w.entry_id WHERE w.n = ?1");
            if let Some(r) = p.conn.query(&sql, &[idx.into()])?.first() {
                return Ok(Some(result_row(&p.id, r, None)));
            }
            continue;
        }
        let cond = "e.source = 'krdict' AND e.level IN (1, 2) AND e.kind = 'word' AND e.gloss IS NOT NULL AND e.gloss != ''";
        let n = p
            .conn
            .query(&format!("SELECT count(*) FROM entries e WHERE {cond}"), &[])?
            .first()
            .and_then(|r| r.int(0))
            .unwrap_or(0);
        if n <= 0 {
            continue;
        }
        let idx = (splitmix64(seed) % n as u64) as i64;
        let sql = format!("SELECT {COLS} FROM entries e WHERE {cond} ORDER BY e.id LIMIT 1 OFFSET ?1");
        if let Some(r) = p.conn.query(&sql, &[idx.into()])?.first() {
            return Ok(Some(result_row(&p.id, r, None)));
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests;

mod enko;
mod home;
pub use home::{home, idiom_home_ok, word_home_ok, Home, HomeEntryRef, HomeExample, HomeGrammar, HomeIdiom, HomeRel, HomeWord};
mod study;
mod study_idioms;
pub use study_idioms::{study_idioms, StudyIdiom, StudyIdiomList};
pub use study::{study_grammar, study_overview, study_topic_words, study_words, StudyCount, StudyGrammar, StudyOverview, StudyTopic, StudyWord};
mod lesson;
pub use lesson::{grammar_lessons, GrammarLesson};
mod seongeo;
pub use seongeo::{seongeo_zh, SeongeoZh};
mod usage;
pub use usage::{confusables, usage_counts, writing_expressions, Confusable, ConfusableWord, UsageCounts, WritingExpr};
pub use enko::{EnKoPhrase, EnKoSense, EnKoWord, EnRelSense, EnRelWord};

mod lookup;
pub use lookup::{lookup_in_text, TextMatch};
mod games;
pub use games::{chain_candidates, chain_check, game_words, game_words_for, GameWord};

/// Background warm-up: step `step` reads one slice of a search index into SQLite's page cache,
/// so that first-time queries don't pay for slow storage reads. Returns false when done.
/// Steps are small (tens of ms cold) so a search queued behind one barely waits.
pub fn warm_step(packs: &[&PackDb], step: usize) -> bool {
    // Many small steps: a keystroke that arrives mid-step waits for that step to finish, so each
    // one must stay well under a frame budget even on the full 표준국어대사전 (~2M forms).
    let hangul = warm_bounds();
    let latin: Vec<String> = std::iter::once(String::new())
        .chain(('b'..='z').map(String::from))
        .chain(std::iter::once("\u{10FFFF}".to_string()))
        .collect();
    let mut steps: Vec<(&PackDb, &str, &str, &str)> = Vec::new();
    for p in packs {
        for w in hangul.windows(2) {
            steps.push((p, "SELECT count(*) FROM entries INDEXED BY entries_hw_rank WHERE hw_norm >= ?1 AND hw_norm < ?2", &w[0], &w[1]));
        }
        if p.caps.forms {
            for w in hangul.windows(2) {
                steps.push((p, "SELECT count(*) FROM forms INDEXED BY forms_form WHERE form >= ?1 AND form < ?2", &w[0], &w[1]));
            }
        }
        if p.id == "core" {
            for w in latin.windows(2) {
                steps.push((p, "SELECT count(*) FROM gloss_terms WHERE term >= ?1 AND term < ?2", &w[0], &w[1]));
            }
            steps.push((p, "SELECT count(*) FROM hanja_words INDEXED BY hanja_words_ch WHERE ch >= ?1 AND ch < ?2", "", "\u{10FFFF}"));
        }
    }
    let Some((p, sql, a, b)) = steps.get(step) else { return false };
    // A missing index (older pack) just means nothing to warm for this step.
    let _ = p.conn.query(sql, &[(*a).into(), (*b).into()]);
    step + 1 < steps.len()
}

/// "" < 48 equal slices of the Hangul syllable block < U+10FFFF (everything else lands in the ends).
fn warm_bounds() -> Vec<String> {
    const SLICES: u32 = 48;
    let (lo, hi) = (0xAC00u32, 0xD7A4u32);
    let mut v = vec![String::new()];
    for i in 0..SLICES {
        v.push(char::from_u32(lo + (hi - lo) * i / SLICES).unwrap().to_string());
    }
    v.push("\u{10FFFF}".to_string());
    v
}

#[cfg(test)]
mod rerank_tests {
    use super::*;

    #[test]
    fn gloss_position_ignores_plural_and_to() {
        assert_eq!(gloss_position("books; publications; volume; book", "book"), (Some(0), 3));
        assert_eq!(gloss_position("to study", "study"), (Some(0), 1));
        assert_eq!(gloss_position("gift; present", "present"), (Some(1), 2));
        assert_eq!(gloss_position("study; studies", "study"), (Some(0), 1));
        assert_eq!(gloss_position("rainbow", "rain").0, None);
        assert_eq!(singular("futures"), "future");
        assert_eq!(singular("bus"), "bus");
    }
}
