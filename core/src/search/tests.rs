use super::*;
use crate::hangul::norm_headword;

const SCHEMA: &str = r#"
CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT);
CREATE TABLE entries (
  id INTEGER PRIMARY KEY, headword TEXT NOT NULL, hw_norm TEXT NOT NULL, homonym INTEGER,
  hanja TEXT, pos TEXT, pron TEXT, source TEXT NOT NULL, lang TEXT NOT NULL, level INTEGER,
  rank INTEGER NOT NULL, kind TEXT NOT NULL, gloss TEXT, data TEXT NOT NULL);
CREATE INDEX entries_hw ON entries(hw_norm);
CREATE INDEX entries_rank ON entries(rank);
CREATE TABLE forms (form TEXT NOT NULL, entry_id INTEGER NOT NULL);
CREATE INDEX forms_form ON forms(form);
CREATE TABLE hanja_words (ch TEXT NOT NULL, entry_id INTEGER NOT NULL);
CREATE INDEX hanja_words_ch ON hanja_words(ch);
"#;

const CORE_ONLY: &str = r#"
CREATE VIRTUAL TABLE entries_fts USING fts5(en, content='', tokenize='porter unicode61');
CREATE TABLE hanja_chars (ch TEXT PRIMARY KEY, readings TEXT, meaning_en TEXT, strokes INTEGER, radical TEXT, word_count INTEGER);
CREATE TABLE sentences (id INTEGER PRIMARY KEY, ko TEXT NOT NULL, en TEXT, source TEXT);
CREATE VIRTUAL TABLE sentences_fts USING fts5(ko, content='sentences', content_rowid='id', tokenize='trigram');
CREATE TABLE grammar (id INTEGER PRIMARY KEY, entry_id INTEGER, pattern TEXT NOT NULL, category TEXT NOT NULL, level INTEGER, summary_en TEXT, sort INTEGER);
"#;

struct E {
    id: i64,
    hw: &'static str,
    hanja: Option<&'static str>,
    pos: &'static str,
    source: &'static str,
    level: Option<i64>,
    rank: i64,
    kind: &'static str,
    gloss: &'static str,
    forms: &'static [&'static str],
}

#[allow(clippy::too_many_arguments)]
const fn e(
    id: i64,
    hw: &'static str,
    hanja: Option<&'static str>,
    pos: &'static str,
    source: &'static str,
    level: Option<i64>,
    rank: i64,
    gloss: &'static str,
    forms: &'static [&'static str],
) -> E {
    E { id, hw, hanja, pos, source, level, rank, kind: "word", gloss, forms }
}

const CORE: &[E] = &[
    e(1, "학교", Some("學校"), "noun", "krdict", Some(1), 100, "school", &["학교가", "학교는"]),
    e(2, "학생", Some("學生"), "noun", "krdict", Some(1), 110, "student", &[]),
    e(3, "가다", None, "verb", "krdict", Some(1), 50, "to go", &["갔다", "가요"]),
    e(4, "먹다", None, "verb", "krdict", Some(1), 60, "to eat", &["먹어요"]),
    e(5, "춥다", None, "adjective", "krdict", Some(1), 120, "cold (weather)", &[]),
    e(6, "듣다", None, "verb", "krdict", Some(1), 130, "to listen; to hear", &[]),
    e(7, "들다", None, "verb", "krdict", Some(2), 400, "to hold; to enter", &[]),
    e(8, "돕다", None, "verb", "krdict", Some(2), 410, "to help", &[]),
    e(9, "모르다", None, "verb", "krdict", Some(1), 140, "not to know", &[]),
    e(10, "공부하다", None, "verb", "krdict", Some(1), 150, "to study", &[]),
    e(11, "공부", None, "noun", "krdict", Some(1), 70, "study; studies", &[]),
    e(12, "하다", None, "verb", "krdict", Some(1), 10, "to do", &[]),
    e(13, "빨갛다", None, "adjective", "krdict", Some(1), 300, "red", &[]),
    e(14, "살다", None, "verb", "krdict", Some(1), 160, "to live", &[]),
    e(15, "학교", Some("學校"), "noun", "wikt", None, 2000, "school (an institution)", &[]),
    e(16, "학교", Some("學校"), "noun", "kengdic", None, 3000, "school", &[]),
    e(17, "대학교", Some("大學校"), "noun", "krdict", Some(1), 105, "university", &[]),
    e(18, "-아서/어서", None, "ending", "krdict", Some(1), 20, "because; and then", &[]),
    e(19, "학년", Some("學年"), "noun", "krdict", Some(2), 500, "school year; grade", &[]),
    e(20, "사랑", None, "noun", "krdict", Some(1), 80, "love", &[]),
    e(21, "학", None, "noun", "krdict", Some(3), 900, "crane (bird)", &[]),
    e(22, "선생님", None, "noun", "krdict", Some(1), 90, "teacher", &[]),
    e(23, "샘", None, "noun", "krdict", Some(1), 95, "teacher (short for 선생님의 준말)", &[]),
];

const STDICT: &[E] = &[
    e(1, "학교", Some("學校"), "noun", "stdict", None, 9000, "", &["학교의"]),
    e(2, "가다", None, "verb", "stdict", None, 9010, "", &["갔다"]),
    e(3, "학문", Some("學問"), "noun", "stdict", None, 9020, "", &[]),
];

fn insert(conn: &Conn, pack: &str, items: &[E]) {
    for it in items {
        let data = serde_json::json!({
            "senses": [{ "gloss": it.gloss, "def": format!("definition of {}", it.gloss), "examples": [{"ko": "예문", "en": "example"}] }],
            "related": [{"type": "derived", "word": "파생"}],
        })
        .to_string();
        conn.query(
            "INSERT INTO entries (id, headword, hw_norm, homonym, hanja, pos, pron, source, lang, level, rank, kind, gloss, data) \
             VALUES (?1,?2,?3,NULL,?4,?5,NULL,?6,?7,?8,?9,?10,?11,?12)",
            &[
                it.id.into(),
                it.hw.into(),
                norm_headword(it.hw).into(),
                it.hanja.into(),
                it.pos.into(),
                it.source.into(),
                (if pack == "stdict" { "ko" } else { "en" }).into(),
                it.level.map_or(Val::Null, Val::Int),
                it.rank.into(),
                it.kind.into(),
                (if it.gloss.is_empty() { Val::Null } else { it.gloss.into() }),
                data.into(),
            ],
        )
        .unwrap();
        for f in it.forms {
            conn.query("INSERT INTO forms VALUES (?1, ?2)", &[(*f).into(), it.id.into()]).unwrap();
        }
        for ch in it.hanja.unwrap_or("").chars() {
            conn.query("INSERT INTO hanja_words VALUES (?1, ?2)", &[ch.to_string().into(), it.id.into()]).unwrap();
        }
    }
}

fn build_core() -> PackDb {
    let c = Conn::open_memory().unwrap();
    c.exec(SCHEMA).unwrap();
    c.exec(CORE_ONLY).unwrap();
    c.exec("INSERT INTO meta VALUES ('pack','core'), ('version','2025.01.test')").unwrap();
    insert(&c, "core", CORE);
    // choseong column + index, as the pipeline builds them
    c.exec("ALTER TABLE entries ADD COLUMN cho TEXT").unwrap();
    for it in CORE {
        let hw = norm_headword(it.hw);
        let cho: Option<String> = hw.chars().map(crate::hangul::initial_of).collect();
        if let Some(cho) = cho.filter(|c| !c.is_empty()) {
            c.query("UPDATE entries SET cho = ?1 WHERE id = ?2", &[cho.into(), it.id.into()]).unwrap();
        }
    }
    c.exec("CREATE INDEX entries_cho ON entries(cho, rank) WHERE cho IS NOT NULL").unwrap();
    // contentless FTS rows (rowid = entries.id)
    for it in CORE {
        if it.source == "krdict" || it.id == 15 {
            c.query(
                "INSERT INTO entries_fts(rowid, en) VALUES (?1, ?2)",
                &[it.id.into(), format!("{} definition of {}", it.gloss, it.gloss).into()],
            )
            .unwrap();
        }
    }
    for (ch, rd, mean, st, rad, wc) in [
        ("學", "학", "to study; learning", 16, "子", 6),
        ("校", "교", "school", 10, "木", 3),
        ("生", "생", "to live; to be born", 5, "生", 1),
    ] {
        c.query(
            "INSERT INTO hanja_chars VALUES (?1,?2,?3,?4,?5,?6)",
            &[ch.into(), rd.into(), mean.into(), (st as i64).into(), rad.into(), (wc as i64).into()],
        )
        .unwrap();
    }
    for (i, (ko, en)) in [
        ("저는 학교에 갑니다.", "I go to school."),
        ("학교는 아홉 시에 시작해요.", "School starts at nine."),
        ("나는 학생이에요.", "I am a student."),
        ("학교", "school"),
        ("사랑은 아름다운 것이다.", "Love is a beautiful thing."),
    ]
    .iter()
    .enumerate()
    {
        c.query("INSERT INTO sentences VALUES (?1,?2,?3,'tatoeba')", &[(i as i64 + 1).into(), (*ko).into(), (*en).into()])
            .unwrap();
    }
    // a krdict example: Korean only, shorter than the translated ones
    c.query("INSERT INTO sentences VALUES (6, '학교에 간다.', NULL, 'krdict')", &[]).unwrap();
    // a reviewed example written for one meaning (word_en): longer than the corpus sentences, still listed first
    c.query("INSERT INTO sentences VALUES (7, '우리 학교에 새 도서관이 생겼다.', 'Our school got a new library.', 'hanppuri')", &[]).unwrap();
    c.exec("INSERT INTO sentences_fts(sentences_fts) VALUES('rebuild')").unwrap();
    c.exec(
        "INSERT INTO grammar VALUES (1, 18, '-아서/어서', 'Connective endings', 1, 'because', 2), \
         (2, NULL, '이/가', 'Particles', 1, 'subject', 1), (3, NULL, '-았/었-', 'Pre-final endings', 1, 'past', 3)",
    )
    .unwrap();
    PackDb::new("core", c).unwrap()
}

fn build_stdict() -> PackDb {
    let c = Conn::open_memory().unwrap();
    c.exec(SCHEMA).unwrap();
    c.exec("INSERT INTO meta VALUES ('pack','stdict')").unwrap();
    insert(&c, "stdict", STDICT);
    PackDb::new("stdict", c).unwrap()
}

fn heads(r: &SearchResult) -> Vec<String> {
    r.rows.iter().map(|r| format!("{}:{}", r.source, r.headword)).collect()
}

#[test]
fn caps_detected() {
    let core = build_core();
    assert!(core.caps.entries_fts && core.caps.hanja_chars && core.caps.sentences_fts && core.caps.grammar);
    let st = build_stdict();
    assert!(st.caps.forms && !st.caps.entries_fts && !st.caps.grammar && !st.caps.sentences);
    assert_eq!(core.meta("version").as_deref(), Some("2025.01.test"));
    assert!(PackDb::new("x", Conn::open_memory().unwrap()).is_err());
}

#[test]
fn hangul_exact_then_prefix_with_via() {
    let (core, st) = (build_core(), build_stdict());
    let r = search(&[&core, &st], "학교", None).unwrap();
    assert_eq!(r.mode, "hangul");
    // exact matches first: krdict (rank 100), wikt, kengdic, stdict by rank
    assert_eq!(
        heads(&r)[..4],
        ["krdict:학교", "wikt:학교", "kengdic:학교", "stdict:학교"].map(String::from)
    );
    assert!(r.rows[..4].iter().all(|x| x.via == Some("exact")));
    // prefix rows afterwards; none repeated
    let prefix: Vec<_> = r.rows.iter().filter(|x| x.via == Some("prefix")).collect();
    assert!(prefix.is_empty() || prefix.iter().all(|x| x.hw_norm.starts_with("학교")));
    let mut ids: Vec<_> = r.rows.iter().map(|x| (x.pack.clone(), x.id)).collect();
    let n = ids.len();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), n);
}

#[test]
fn hangul_prefix_ordered_by_rank_and_limited() {
    let (core, st) = (build_core(), build_stdict());
    let r = search(&[&core, &st], "학", None).unwrap();
    let hw: Vec<_> = r.rows.iter().map(|x| x.headword.as_str()).collect();
    // exact '학' (crane) first, then prefix by rank: 학교(100) 학생(110) 학년(500) ... 학문(stdict)
    assert_eq!(hw[0], "학");
    assert_eq!(r.rows[0].via, Some("exact"));
    let pre: Vec<_> = r.rows.iter().filter(|x| x.via == Some("prefix")).map(|x| x.headword.clone()).collect();
    assert_eq!(&pre[..3], ["학교", "학생", "학년"]);
    // one-syllable queries scan the core pack only (stdict-only 학문 is not a prefix hit) ...
    assert!(!pre.contains(&"학문".to_string()));
    assert!(r.rows.iter().all(|x| x.via != Some("prefix") || x.pack == "core"));
    // ... but two-syllable queries still prefix-scan every pack
    let r2 = search(&[&core, &st], "학문", None).unwrap();
    assert!(r2.rows.iter().any(|x| x.pack == "stdict" && x.via == Some("exact")));
    assert!(r.rows.windows(2).filter(|w| w[0].via == Some("prefix") && w[1].via == Some("prefix")).all(|w| w[0].rank <= w[1].rank));
    let r = search(&[&core, &st], "학", Some(2)).unwrap();
    assert_eq!(r.rows.len(), 2);
}

#[test]
fn hangul_prefix_does_not_cross_into_other_syllables() {
    let core = build_core();
    let r = search(&[&core], "사", None).unwrap();
    let hw: Vec<_> = r.rows.iter().map(|x| x.headword.clone()).collect();
    assert!(hw.contains(&"사랑".to_string()));
    assert!(!hw.contains(&"선생님".to_string()));
}

#[test]
fn hangul_forms_match() {
    let (core, st) = (build_core(), build_stdict());
    let r = search(&[&core, &st], "갔다", None).unwrap();
    let forms: Vec<_> = r.rows.iter().filter(|x| x.via == Some("form")).map(|x| format!("{}:{}", x.source, x.headword)).collect();
    assert_eq!(forms, ["krdict:가다", "stdict:가다"]);
    // the first row is the form match; deconjugation does not duplicate it
    assert_eq!(r.rows[0].via, Some("form"));
    assert_eq!(r.rows.iter().filter(|x| x.source == "krdict" && x.headword == "가다").count(), 1);
}

#[test]
fn hangul_deconjugation_filtered_by_existence() {
    let (core, st) = (build_core(), build_stdict());
    let r = search(&[&core, &st], "갔어요", None).unwrap();
    assert_eq!(r.rows[0].headword, "가다");
    assert_eq!(r.rows[0].via, Some("deconj"));
    assert_eq!(r.rows[0].source, "krdict");
    let d = r.deconj.as_ref().unwrap();
    assert!(d.iter().all(|x| ["가다"].contains(&x.lemma.as_str()) || r.rows.iter().any(|y| y.hw_norm == x.lemma)));
    assert_eq!(d[0].lemma, "가다");
    assert_eq!(d[0].rule, "past -았/었- + polite -아요/어요");
    assert!(r.grammar_hints.as_ref().unwrap().contains(&"-았/었-".to_string()));
    // candidates that are not in the database never appear
    assert!(!d.iter().any(|x| x.lemma == "그다"));
}

#[test]
fn hangul_irregular_lookups() {
    let (core, st) = (build_core(), build_stdict());
    for (q, lemma) in [
        ("추워요", "춥다"),
        ("들어요", "듣다"),
        ("들어요", "들다"),
        ("도와요", "돕다"),
        ("몰라요", "모르다"),
        ("빨개요", "빨갛다"),
        ("사는", "살다"),
        ("공부했어요", "공부하다"),
        ("공부했어요", "공부"),
        ("학교에서", "학교"),
        ("먹었어요", "먹다"),
    ] {
        let r = search(&[&core, &st], q, None).unwrap();
        assert!(
            r.rows.iter().any(|x| x.headword == lemma && x.via == Some("deconj")),
            "{q} should find {lemma}: {:?}",
            heads(&r)
        );
    }
}

#[test]
fn hangul_deconj_order_follows_candidate_rank() {
    let core = build_core();
    let r = search(&[&core], "들어요", None).unwrap();
    let d: Vec<_> = r.rows.iter().filter(|x| x.via == Some("deconj")).map(|x| x.headword.clone()).collect();
    assert_eq!(d, ["들다", "듣다"]);
}

#[test]
fn hangul_query_normalisation() {
    let core = build_core();
    let r = search(&[&core], "  -아서/어서 ", None).unwrap();
    assert_eq!(r.rows[0].headword, "-아서/어서");
    let r = search(&[&core], "학 교", None).unwrap();
    assert_eq!(r.rows[0].headword, "학교");
}

#[test]
fn query_is_normalised_nfkc() {
    assert_eq!(normalize_query("  Ａｐｐｌｅ  "), "apple");
    assert_eq!(normalize_query("ｶﾞ"), "ガ");
    assert_eq!(normalize_query("﨑"), "崎"); // unified compat ideograph with no NFKC mapping
    assert_eq!(normalize_query("\u{F900}"), "\u{8C48}"); // NFKC compatibility ideograph
    assert_eq!(normalize_query("ㅎㄱ"), "ㅎㄱ"); // compatibility jamo stay as typed
    assert_eq!(normalize_query("ﾎﾞ"), "ボ");
    assert_eq!(normalize_query("ᄒ\u{1161}ᆨ"), "학"); // decomposed hangul recomposes
    assert_eq!(normalize_query(&"가".repeat(500)).chars().count(), MAX_QUERY_CHARS);
    let core = build_core();
    assert_eq!(search(&[&core], "ＳＣＨＯＯＬ", None).unwrap().mode, "english");
    assert!(!search(&[&core], "ＳＣＨＯＯＬ", None).unwrap().rows.is_empty());
    assert_eq!(search(&[&core], "ｶﾞ", None).unwrap().mode, "english"); // katakana: no crash
    // half-width hangul letters become compatibility jamo
    assert_eq!(normalize_query("\u{FFA1}\u{FFA4}"), "ㄱㄴ");
}

#[test]
fn long_queries_are_bounded() {
    let core = build_core();
    let t = std::time::Instant::now();
    for q in [vec!["a"; 5000].join(" "), vec!["school"; 3000].join(" "), "학".repeat(10_000), vec!["學"; 5000].join(" ")] {
        let _ = search(&[&core], &q, None).unwrap();
    }
    assert!(t.elapsed().as_secs() < 5);
    assert!(fts_query(&vec!["w"; 50].join(" ")).unwrap().matches('"').count() / 2 <= MAX_FTS_TOKENS);
}

#[test]
fn mixed_script_query() {
    let (core, st) = (build_core(), build_stdict());
    let r = search(&[&core, &st], "학교 school", None).unwrap();
    assert_eq!(r.mode, "hangul");
    assert_eq!(r.rows[0].headword, "학교");
    let r = search(&[&core], "가다 school", None).unwrap();
    assert_eq!(r.rows[0].headword, "가다");
    // English results follow the Hangul ones
    let pos_school = r.rows.iter().position(|x| x.gloss.as_deref().is_some_and(|g| g.starts_with("school"))).unwrap();
    assert!(pos_school > 0);
}

#[test]
fn choseong_search() {
    let core = build_core();
    let r = search(&[&core], "ㅎㄱ", None).unwrap();
    assert_eq!(r.mode, "hangul");
    let h: Vec<_> = r.rows.iter().map(|r| r.headword.as_str()).collect();
    assert!(h.contains(&"학교"), "{h:?}");
    assert!(!h.contains(&"학생"));
    assert!(r.rows.windows(2).all(|w| w[0].rank <= w[1].rank));
    // full-width / half-width jamo input
    assert!(!search(&[&core], "\u{FFBE}\u{FFA1}", None).unwrap().rows.is_empty());
    assert!(search(&[&core], "ㅌㅌ", None).unwrap().rows.is_empty());
    // a pack without the column falls back to the ordinary jamo search
    let st = build_stdict();
    assert_eq!(search(&[&st], "ㅎㄱ", None).unwrap().mode, "hangul");
}

#[test]
fn pack_selection_is_respected() {
    let (core, st) = (build_core(), build_stdict());
    let only_core = search(&[&core], "학교", None).unwrap();
    assert!(only_core.rows.iter().all(|r| r.pack == "core"));
    let only_st = search(&[&st], "학교", None).unwrap();
    assert!(only_st.rows.iter().all(|r| r.pack == "stdict" && r.source == "stdict"));
    let none = search(&[], "학교", None).unwrap();
    assert!(none.rows.is_empty());
}

#[test]
fn english_fts_prefix_and_ranking() {
    let (core, st) = (build_core(), build_stdict());
    let r = search(&[&core, &st], "school", None).unwrap();
    assert_eq!(r.mode, "english");
    assert!(r.rows.iter().all(|x| x.via == Some("fts") && x.pack == "core"));
    let hw: Vec<_> = r.rows.iter().map(|x| x.headword.clone()).collect();
    assert!(hw.contains(&"학교".to_string()));
    assert!(hw.contains(&"학년".to_string()));
    // prefix on the last token
    let r = search(&[&core], "scho", None).unwrap();
    assert!(r.rows.iter().any(|x| x.headword == "학교"));
    // multiple tokens: AND, last token prefix
    let r = search(&[&core], "to ea", None).unwrap();
    assert!(r.rows.iter().any(|x| x.headword == "먹다"), "{:?}", heads(&r));
    // porter stemming
    let r = search(&[&core], "studies", None).unwrap();
    assert!(r.rows.iter().any(|x| x.headword == "공부"), "{:?}", heads(&r));
    // limit
    assert_eq!(search(&[&core], "school", Some(1)).unwrap().rows.len(), 1);
}

#[test]
fn english_query_escaping() {
    let core = build_core();
    for q in ["school\"", "\"", "sch\"ool", "a*b", "to (eat)", "-", "NEAR(", "AND", "學school?", "school OR"] {
        let r = search(&[&core], q, None);
        assert!(r.is_ok(), "query {q:?} errored: {:?}", r.err());
    }
    assert!(search(&[&core], "!!!", None).unwrap().rows.is_empty());
    assert_eq!(fts_query("it's \"quoted\" text").unwrap(), "\"it\" \"s\" \"quoted\" \"text\"*");
    assert_eq!(fts_query("Hello").unwrap(), "\"hello\"*");
    assert_eq!(fts_query("???"), None);
}

#[test]
fn english_empty_and_stdict_only() {
    let (core, st) = (build_core(), build_stdict());
    assert!(search(&[&core], "   ", None).unwrap().rows.is_empty());
    // stdict has no FTS: english search simply yields nothing for it
    assert!(search(&[&st], "school", None).unwrap().rows.is_empty());
}

#[test]
fn hanja_single_char() {
    let (core, st) = (build_core(), build_stdict());
    let r = search(&[&core, &st], "學", None).unwrap();
    assert_eq!(r.mode, "hanja");
    let cards = r.hanja.as_ref().unwrap();
    assert_eq!(cards.len(), 1);
    assert_eq!(cards[0].ch, "學");
    assert_eq!(cards[0].readings.as_deref(), Some("학"));
    assert_eq!(cards[0].strokes, Some(16));
    let hw: Vec<_> = r.rows.iter().map(|x| x.headword.clone()).collect();
    for w in ["학교", "학생", "학년", "학문", "대학교"] {
        assert!(hw.contains(&w.to_string()), "{w} missing from {hw:?}");
    }
    assert!(r.rows.iter().all(|x| x.via == Some("hanja")));
    assert!(r.rows.windows(2).all(|w| w[0].rank <= w[1].rank));
}

#[test]
fn hanja_multi_char() {
    let (core, st) = (build_core(), build_stdict());
    let r = search(&[&core, &st], "學校", None).unwrap();
    assert_eq!(r.hanja.as_ref().unwrap().len(), 2);
    assert_eq!(r.rows[0].headword, "학교");
    // exact hanja first, then words that merely contain it (大學校)
    let hw: Vec<_> = r.rows.iter().map(|x| x.headword.clone()).collect();
    assert!(hw.contains(&"대학교".to_string()));
    assert!(hw.iter().position(|h| h == "학교").unwrap() < hw.iter().position(|h| h == "대학교").unwrap());
    // char with no card
    let r = search(&[&core], "學問", None).unwrap();
    assert_eq!(r.hanja.as_ref().unwrap().len(), 1);
}

#[test]
fn entries_and_entry_lookup() {
    let (core, st) = (build_core(), build_stdict());
    let v = entries_by_headword(&[&core, &st], "학교").unwrap();
    assert_eq!(v.len(), 4);
    assert_eq!(v[0].source, "krdict");
    assert_eq!(v[0].data["senses"][0]["gloss"], "school");
    assert_eq!(v[0].data["related"][0]["word"], "파생");
    assert_eq!(v[0].hanja.as_deref(), Some("學校"));
    assert!(entries_by_headword(&[&core], "없는말").unwrap().is_empty());
    assert!(entries_by_headword(&[&core], "").unwrap().is_empty());
    assert_eq!(entries_by_headword(&[&core], "-아서/어서").unwrap().len(), 1);

    let e = entry(&[&core, &st], "stdict", 1).unwrap().unwrap();
    assert_eq!(e.headword, "학교");
    assert_eq!(e.lang, "ko");
    assert!(entry(&[&core, &st], "krdict", 9999).unwrap().is_none());
    assert!(entry(&[&core], "stdict", 1).unwrap().is_none());
}

#[test]
fn hanja_char_and_words_paging() {
    let (core, st) = (build_core(), build_stdict());
    let h = hanja_char(&[&core, &st], "校").unwrap().unwrap();
    assert_eq!(h.meaning_en.as_deref(), Some("school"));
    assert_eq!(h.radical.as_deref(), Some("木"));
    assert!(hanja_char(&[&core], "鬱").unwrap().is_none());
    assert!(hanja_char(&[&st], "校").unwrap().is_none());

    let all = words_with_hanja(&[&core, &st], "學", 50, 0).unwrap();
    assert!(all.len() >= 6);
    let page1 = words_with_hanja(&[&core, &st], "學", 3, 0).unwrap();
    let page2 = words_with_hanja(&[&core, &st], "學", 3, 3).unwrap();
    assert_eq!(page1.len(), 3);
    let mut joined: Vec<_> = page1.iter().chain(page2.iter()).map(|r| (r.pack.clone(), r.id)).collect();
    let expect: Vec<_> = all.iter().take(joined.len()).map(|r| (r.pack.clone(), r.id)).collect();
    assert_eq!(joined.len(), expect.len());
    joined.sort();
    let mut e2 = expect.clone();
    e2.sort();
    assert_eq!(joined, e2);
    assert!(words_with_hanja(&[&core], "學", 3, 1000).unwrap().is_empty());
}

#[test]
fn sentences_trigram_and_like_fallback() {
    let (core, st) = (build_core(), build_stdict());
    // >= 3 chars: FTS5 trigram
    let s = sentences(&[&core, &st], "학교에", 10).unwrap();
    assert_eq!(s.len(), 3);
    // the reviewed word_en sentence first (a common spelling's corpus must not crowd it out: 선물 先物 in CI)
    assert_eq!((s[0].source.as_str(), s[0].en.as_deref()), ("hanppuri", Some("Our school got a new library.")));
    assert_eq!(s[1].ko, "저는 학교에 갑니다."); // translated before untranslated, though longer
    assert_eq!(s[1].source, "tatoeba");
    assert_eq!((s[2].ko.as_str(), s[2].en.as_deref(), s[2].source.as_str()), ("학교에 간다.", None, "krdict"));
    // the limit keeps the reviewed sentence, then translated ones
    assert_eq!(sentences(&[&core], "학교에", 1).unwrap()[0].source, "hanppuri");
    assert_eq!(sentences(&[&core], "학교에", 2).unwrap()[1].source, "tatoeba");
    // 2 chars: LIKE fallback, same order, then shortest first
    let s = sentences(&[&core], "학교", 10).unwrap();
    assert_eq!(s.len(), 5);
    assert_eq!(s[0].source, "hanppuri");
    assert_eq!(s[1].ko, "학교");
    assert_eq!(s[4].ko, "학교에 간다.");
    assert_eq!(sentences(&[&core], "학교", 2).unwrap().len(), 2);
    // packs without the meaning-tag table: no tags, no error
    assert!(sentence_meanings(&[&core, &st], "학교").unwrap().is_empty());
    // LIKE wildcards are literal
    assert!(sentences(&[&core], "%", 5).unwrap().is_empty());
    assert!(sentences(&[&core], "_", 5).unwrap().is_empty());
    assert!(sentences(&[&core], "", 5).unwrap().is_empty());
    // quote in trigram query is safe
    assert!(sentences(&[&core], "학\"교에", 5).is_ok());
    // stdict has no sentences
    assert!(sentences(&[&st], "학교에", 5).unwrap().is_empty());
}

#[test]
fn grammar_list_sorted() {
    let core = build_core();
    let g = grammar_list(&[&core]).unwrap();
    let pats: Vec<_> = g.iter().map(|x| x.pattern.as_str()).collect();
    assert_eq!(pats, ["이/가", "-아서/어서", "-았/었-"]);
    assert_eq!(g[1].entry_id, Some(18));
    assert_eq!(g[0].entry_id, None);
    assert_eq!(g[1].category, "Connective endings");
    assert!(grammar_list(&[&build_stdict()]).unwrap().is_empty());
}

#[test]
fn word_of_day_is_deterministic_and_eligible() {
    let core = build_core();
    let a = word_of_day(&[&core], "2025-03-14").unwrap().unwrap();
    let b = word_of_day(&[&core], "2025-03-14").unwrap().unwrap();
    assert_eq!(a, b);
    assert_eq!(a.source, "krdict");
    assert!(matches!(a.level, Some(1) | Some(2)));
    assert_eq!(a.kind, "word");
    let mut seen = HashSet::new();
    for d in 1..=28 {
        let w = word_of_day(&[&core], &format!("2025-02-{d:02}")).unwrap().unwrap();
        assert!(matches!(w.level, Some(1) | Some(2)));
        seen.insert(w.id);
    }
    assert!(seen.len() >= 5, "poor spread: {seen:?}");
    assert!(word_of_day(&[&build_stdict()], "2025-01-01").unwrap().is_none());
    // garbage dates still give something stable
    assert_eq!(word_of_day(&[&core], "garbage").unwrap(), word_of_day(&[&core], "garbage").unwrap());
}

#[test]
fn date_parsing() {
    assert_eq!(days_from_date("1970-01-01"), Some(0));
    assert_eq!(days_from_date("1970-01-02"), Some(1));
    assert_eq!(days_from_date("2000-03-01"), Some(11017));
    assert_eq!(days_from_date("2025-03-14T10:00:00Z"), Some(20161));
    assert_eq!(days_from_date("nope"), None);
    assert_eq!(days_from_date("2025-13-01"), None);
}

#[test]
fn script_routing() {
    let core = build_core();
    assert_eq!(search(&[&core], "가", None).unwrap().mode, "hangul");
    assert_eq!(search(&[&core], "ㄱ", None).unwrap().mode, "hangul");
    assert_eq!(search(&[&core], "學", None).unwrap().mode, "hanja");
    assert_eq!(search(&[&core], "love", None).unwrap().mode, "english");
    assert_eq!(search(&[&core], "學생", None).unwrap().mode, "hangul");
}

// ---- optional tests against real data (skipped when absent) ---------------------------------

fn open_real(path: &std::path::Path, id: &str) -> Option<PackDb> {
    if !path.exists() {
        return None;
    }
    PackDb::new(id, Conn::open_path(path.to_str()?, true).ok()?).ok()
}

#[test]
fn pipeline_output_if_present() {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../pipeline/out/core.sqlite");
    let Some(core) = open_real(&p, "core") else {
        eprintln!("skipping: {} not found", p.display());
        return;
    };
    let r = search(&[&core], "학교", None).unwrap();
    assert!(!r.rows.is_empty(), "pipeline core.sqlite has no 학교");
    assert!(!search(&[&core], "school", None).unwrap().rows.is_empty());
    let r = search(&[&core], "갔어요", None).unwrap();
    assert!(r.rows.iter().any(|x| x.headword == "가다"));
    assert!(!grammar_list(&[&core]).unwrap().is_empty());
    assert!(word_of_day(&[&core], "2025-06-01").unwrap().is_some());
    // English ranking: the everyday word comes first.
    for (q, want) in [("eat", "먹다"), ("school", "학교"), ("go", "가다"), ("water", "물"), ("snow", "눈"), ("thank", "고맙다|감사하다"), ("beautiful", "아름답다"), ("love", "사랑")] {
        let rows = search(&[&core], q, None).unwrap().rows;
        let top: Vec<String> = rows.iter().take(8).map(|r| format!("{}({})", r.headword, r.source)).collect();
        eprintln!("{q}: {}", top.join(", "));
        let want: Vec<&str> = want.split('|').collect();
        assert!(rows.iter().take(5).any(|r| want.contains(&r.headword.as_str())), "{q}: expected {want:?} in top 5, got {top:?}");
    }
}

/// The app's committed fixture packs (gzip chunks + manifest) built by app/scripts/make-fixture.py.
#[test]
fn app_fixture_if_present() {
    use std::io::Read;
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../app/public/data");
    let Ok(manifest) = std::fs::read_to_string(dir.join("manifest.json")) else {
        eprintln!("skipping: no app fixture");
        return;
    };
    let m: serde_json::Value = serde_json::from_str(&manifest).unwrap();
    let tmp = std::env::temp_dir().join(format!("kdict-core-fixture-{}", std::process::id()));
    std::fs::create_dir_all(&tmp).unwrap();
    let mut dbs = Vec::new();
    let mut texts: Option<PackDb> = None;
    for pack in m["packs"].as_array().unwrap() {
        let id = pack["id"].as_str().unwrap();
        let mut gz = Vec::new();
        for c in pack["chunks"].as_array().unwrap() {
            let name = c.as_str().or_else(|| c["file"].as_str()).unwrap();
            gz.extend(std::fs::read(dir.join(name)).unwrap());
        }
        let mut raw = Vec::new();
        flate2::read::GzDecoder::new(&gz[..]).read_to_end(&mut raw).unwrap();
        assert_eq!(raw.len() as u64, pack["bytes"].as_u64().unwrap());
        let path = tmp.join(format!("{id}.sqlite"));
        std::fs::write(&path, raw).unwrap();
        let db = open_real(&path, id).unwrap();
        if db.caps.texts {
            texts = Some(db); // the Reader library has no entries: not a dictionary pack
        } else {
            dbs.push(db);
        }
    }
    if let Some(t) = &texts {
        let list = crate::texts::list_texts(Some(t)).unwrap();
        assert!(!list.is_empty() && list.iter().all(|x| !x.title_ko.is_empty()));
        let doc = crate::texts::get_text(Some(t), &list[0].id).unwrap().unwrap();
        assert!(!doc.paragraphs.is_empty());
    }
    let refs: Vec<&PackDb> = dbs.iter().collect();
    let r = search(&refs, "학교", None).unwrap();
    assert_eq!(r.rows[0].headword, "학교");
    assert!(search(&refs, "갔어요", None).unwrap().rows.iter().any(|x| x.headword == "가다"));
    assert!(search(&refs, "추워요", None).unwrap().rows.iter().any(|x| x.headword == "춥다"));
    assert!(search(&refs, "school", None).unwrap().rows.iter().any(|x| x.headword == "학교"));
    assert!(search(&refs, "學", None).unwrap().hanja.is_some());
    // (the committed fixture may have been generated without sentences)
    let n = dbs[0].conn.query("SELECT count(*) FROM sentences", &[]).unwrap()[0].int(0).unwrap();
    if n > 0 {
        assert!(!sentences(&refs, "학교에", 5).unwrap().is_empty());
    }
    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn any_number_of_packs_are_merged_by_rank() {
    const OPEN: &[E] = &[e(1, "학교", Some("學校"), "noun", "opendict", None, 9500, "", &["학교의"]), e(2, "학당", Some("學堂"), "noun", "opendict", None, 9600, "", &[])];
    let c = Conn::open_memory().unwrap();
    c.exec(SCHEMA).unwrap();
    insert(&c, "opendict", OPEN);
    let open = PackDb::new("opendict", c).unwrap();
    let (core, st) = (build_core(), build_stdict());
    let r = search(&[&core, &st, &open], "학교", None).unwrap();
    let ex: Vec<_> = r.rows.iter().filter(|x| x.via == Some("exact")).map(|x| x.source.clone()).collect();
    assert_eq!(ex, ["krdict", "wikt", "kengdic", "stdict", "opendict"]);
    let h = search(&[&core, &st, &open], "學", None).unwrap();
    assert!(h.rows.iter().any(|x| x.source == "opendict" && x.headword == "학당"));
    assert!(search(&[&core, &st], "학당", None).unwrap().rows.iter().all(|x| x.source != "opendict"));
}

/// Fresh connections for every measurement, so each number is a cold first run; "misses" is
/// SQLite's pager cache-miss count (pages read from the file), the native proxy for OPFS reads.
fn open_cold(dir: &std::path::Path) -> Vec<PackDb> {
    ["core", "stdict", "opendict"]
        .iter()
        .filter_map(|id| open_real(&dir.join(format!("{id}.sqlite")), id))
        .inspect(|p| {
            p.conn.exec("PRAGMA cache_size = -49152").unwrap();
        })
        .collect()
}

fn cold<T>(dir: &std::path::Path, label: &str, f: impl Fn(&[&PackDb]) -> T) -> T {
    let packs = open_cold(dir);
    let refs: Vec<&PackDb> = packs.iter().collect();
    for p in &packs {
        p.conn.cache_misses(true);
    }
    let t = std::time::Instant::now();
    let out = f(&refs);
    let ms = t.elapsed().as_secs_f64() * 1000.0;
    let misses: i64 = packs.iter().map(|p| p.conn.cache_misses(false)).sum();
    eprintln!("{label:<24} cold {ms:8.2} ms  {misses:5} page misses");
    out
}

/// Add the newer pipeline structures (covering index, `gloss_terms`, `wotd`, hanja rank) to a
/// fixture pack, the way `pipeline/src/build.rs` writes them.
fn modernize(db: PackDb) -> PackDb {
    let c = db.conn;
    c.exec("CREATE INDEX entries_hw_rank ON entries(hw_norm, rank)").unwrap();
    c.exec("CREATE TABLE gloss_terms (term TEXT NOT NULL, tier INTEGER NOT NULL, score INTEGER NOT NULL, entry_id INTEGER NOT NULL, PRIMARY KEY (term, score, entry_id)) WITHOUT ROWID").unwrap();
    c.exec("CREATE TABLE wotd (n INTEGER PRIMARY KEY, entry_id INTEGER NOT NULL)").unwrap();
    c.exec("INSERT INTO wotd SELECT row_number() OVER (ORDER BY id) - 1, id FROM entries WHERE source = 'krdict' AND level IN (1, 2) AND kind = 'word' AND gloss IS NOT NULL AND gloss != ''").unwrap();
    c.exec("ALTER TABLE hanja_words ADD COLUMN rank INTEGER NOT NULL DEFAULT 0").unwrap();
    c.exec("UPDATE hanja_words SET rank = (SELECT rank FROM entries WHERE entries.id = hanja_words.entry_id)").unwrap();
    c.exec("CREATE INDEX hanja_words_rank ON hanja_words(ch, rank, entry_id)").unwrap();
    for r in c.query("SELECT id, source, kind, rank, gloss FROM entries WHERE gloss IS NOT NULL AND (source = 'krdict' OR id = 15)", &[]).unwrap() {
        let q = match r.string(1).as_str() {
            "krdict" => 0,
            "wikt" => 1,
            "kengdic" => 3,
            _ => 2,
        } + i64::from(matches!(r.string(2).as_str(), "phrase" | "idiom" | "proverb"));
        let mut first = true;
        let mut seen: Vec<String> = Vec::new();
        for item in r.string(4).split([';', ',']) {
            let t = item.trim().to_lowercase();
            let t = t.strip_prefix("to ").unwrap_or(&t).trim().to_string();
            let tier = i64::from(!std::mem::take(&mut first));
            if t.is_empty() || seen.contains(&t) {
                continue;
            }
            seen.push(t.clone());
            c.query(
                "INSERT INTO gloss_terms VALUES (?1, ?2, ?3, ?4)",
                &[t.into(), tier.into(), ((tier + q) * 10_000_000 + r.int(3).unwrap()).into(), r.int(0).unwrap().into()],
            )
            .unwrap();
        }
    }
    PackDb::new(&db.id, c).unwrap()
}

#[test]
fn modern_schema_matches_legacy_results() {
    let (old, new) = (build_core(), modernize(build_core()));
    assert!(new.caps.gloss_terms && new.caps.hw_rank && new.caps.wotd && new.caps.hanja_rank);
    assert!(!old.caps.gloss_terms && !old.caps.hw_rank);
    let ids = |p: &PackDb, q: &str| -> Vec<(String, i64)> {
        search(&[p], q, None).unwrap().rows.iter().map(|r| (r.headword.clone(), r.id)).collect()
    };
    for q in [
        "학교", "학", "가", "갔다", "가다", "ㅎ", "학교가", "공부했어요", "school", "eat", "to eat", "go", "love", "stud", "sch", "teacher",
        "definition", "cold", "hear", "hold", "study", "student", "學", "學校", "校",
    ] {
        assert_eq!(ids(&old, q), ids(&new, q), "query {q}");
    }
    assert_eq!(
        words_with_hanja(&[&old], "學", 10, 0).unwrap().iter().map(|r| r.id).collect::<Vec<_>>(),
        words_with_hanja(&[&new], "學", 10, 0).unwrap().iter().map(|r| r.id).collect::<Vec<_>>()
    );
    assert_eq!(word_of_day(&[&old], "2025-06-01").unwrap().map(|r| r.id), word_of_day(&[&new], "2025-06-01").unwrap().map(|r| r.id));
    // gloss tiers: exact first-gloss, exact later gloss, prefix ("stud" -> student/study)
    let r = search(&[&new], "study", None).unwrap();
    assert_eq!(r.rows[0].headword, "공부");
}

#[test]
#[ignore]
fn perf_real_data() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../pipeline/out");
    for q in ["가", "사", "하", "ㄱ", "가다", "갔어요", "학교", "사랑하", "eat", "school", "go", "e", "ea", "love", "water", "學", "學校"] {
        cold(&dir, &format!("search {q}"), |r| search(r, q, Some(50)).unwrap().rows.len());
    }
    cold(&dir, "entriesByHeadword 먹다", |r| entries_by_headword(r, "먹다").unwrap().len());
    cold(&dir, "hanjaChar 學", |r| hanja_char(r, "學").unwrap().is_some());
    cold(&dir, "wordsWithHanja 學", |r| words_with_hanja(r, "學", 50, 0).unwrap().len());
    cold(&dir, "grammarList", |r| grammar_list(r).unwrap().len());
    cold(&dir, "wordOfDay", |r| word_of_day(r, "2025-06-01").unwrap().is_some());
    cold(&dir, "entry krdict #1", |r| entry(r, "krdict", 1).unwrap().is_some());
}

#[test]
#[ignore]
fn explain_real_data() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../pipeline/out");
    let packs = open_cold(&dir);
    let plan = |p: &PackDb, sql: &str| {
        let all = [Val::Text("가".into()), Val::Text("각".into())];
        let n = if sql.contains("?2") { 2 } else if sql.contains("?1") { 1 } else { 0 };
        let rows = p.conn.query(&format!("EXPLAIN QUERY PLAN {sql}"), &all[..n]).unwrap();
        eprintln!("[{}] {sql}\n    => {}", p.id, rows.iter().map(|r| r.string(3)).collect::<Vec<_>>().join(" | "));
    };
    for p in &packs {
        plan(p, "SELECT id, rank FROM entries INDEXED BY entries_hw_rank WHERE hw_norm >= ?1 AND hw_norm < ?2 ORDER BY rank LIMIT 50");
        plan(p, "SELECT id, rank FROM entries INDEXED BY entries_hw_rank WHERE hw_norm = ?1 ORDER BY rank LIMIT 50");
        plan(p, "SELECT e.id FROM entries e WHERE e.id IN (1,2,3)");
        plan(p, "SELECT e.id FROM entries e WHERE e.source = 'krdict' AND e.id = 5");
        plan(p, "SELECT e.id FROM entries e WHERE e.hw_norm = ?1 ORDER BY e.rank, e.homonym, e.id");
        plan(p, "SELECT e.id FROM forms f JOIN entries e ON e.id = f.entry_id WHERE f.form = ?1 ORDER BY e.rank LIMIT 50");
        plan(p, "SELECT e.id FROM entries e WHERE e.hanja = ?1 ORDER BY e.rank LIMIT 50");
        plan(p, "SELECT e.id FROM entries e WHERE e.hanja >= ?1 AND e.hanja < ?2 ORDER BY e.rank LIMIT 50");
        if p.caps.hanja_words {
            plan(p, "SELECT e.id FROM hanja_words h JOIN entries e ON e.id = h.entry_id WHERE h.ch = ?1 ORDER BY e.rank, e.id LIMIT 50");
        }
        if p.caps.gloss_terms {
            plan(p, "SELECT score, entry_id FROM gloss_terms WHERE term = ?1 ORDER BY score LIMIT 60");
            plan(p, "SELECT tier, score, entry_id FROM gloss_terms WHERE term > ?1 AND term < ?2 LIMIT 2000");
            plan(p, "SELECT * FROM wotd w JOIN entries e ON e.id = w.entry_id WHERE w.n = ?1");
        }
        if p.caps.grammar {
            plan(p, "SELECT id, entry_id, pattern, category, level, summary_en, sort FROM grammar ORDER BY sort, id");
        }
        if p.caps.hanja_chars {
            plan(p, "SELECT ch FROM hanja_chars WHERE ch = ?1");
        }
    }
}

#[test]
#[ignore]
fn scratch_probe() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../pipeline/out");
    let qs: Vec<(&str, Vec<Val>)> = vec![
        ("SELECT id, rank FROM entries INDEXED BY entries_hw_rank WHERE hw_norm >= ?1 AND hw_norm < ?2 ORDER BY rank LIMIT 50", vec!["가".into(), format!("가{}", char::MAX).into()]),
        ("SELECT id, rank FROM entries INDEXED BY entries_hw_rank WHERE hw_norm = ?1 ORDER BY rank LIMIT 50", vec!["가".into()]),
        ("SELECT e.id FROM forms f JOIN entries e ON e.id = f.entry_id WHERE f.form = ?1 ORDER BY e.rank LIMIT 50", vec!["가".into()]),
        ("SELECT e.id, e.headword, e.hanja, e.pos, e.level, e.gloss, e.kind FROM entries e WHERE e.id IN (SELECT id FROM entries INDEXED BY entries_hw_rank WHERE hw_norm >= ?1 AND hw_norm < ?2 ORDER BY rank LIMIT 50)", vec!["가".into(), format!("가{}", char::MAX).into()]),
    ];
    for (sql, params) in qs {
        let packs = open_cold(&dir);
        let p = &packs[0];
        p.conn.cache_misses(true);
        let n = p.conn.query(sql, &params).unwrap().len();
        eprintln!("{n:5} rows {:5} misses  {sql} {:?}", p.conn.cache_misses(false), params[0]);
    }
}

#[test]
#[ignore]
fn scratch_packs() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../pipeline/out");
    for q in ["가", "사", "하", "eat", "school"] {
        for sel in [&["core"][..], &["core", "stdict"], &["core", "stdict", "opendict"]] {
            let packs = open_cold(&dir);
            let refs: Vec<&PackDb> = packs.iter().filter(|p| sel.contains(&p.id.as_str())).collect();
            for p in &packs { p.conn.cache_misses(true); }
            search(&refs, q, Some(50)).unwrap();
            let m: Vec<i64> = packs.iter().map(|p| p.conn.cache_misses(false)).collect();
            eprintln!("{q} {sel:?} misses per pack {m:?}");
        }
    }
}

#[test]
fn warm_up_runs_in_many_small_steps_then_stops() {
    let (core, stdict) = (build_core(), build_stdict());
    let packs = [&core, &stdict];
    let mut steps = 0;
    while warm_step(&packs, steps) {
        steps += 1;
        assert!(steps < 1000, "warm-up never finishes");
    }
    // fine-grained: each pack's headword and form indexes are split into ~49 slices
    assert!(steps > 100, "only {steps} warm-up steps");
    assert!(!warm_step(&packs, steps + 1));
}

#[test]
fn similar_words_share_a_first_gloss() {
    let base = build_core();
    // a second noun glossed "study" (copied from 공부, id 11)
    base.conn.exec("CREATE TEMP TABLE t AS SELECT * FROM entries WHERE id = 11; UPDATE t SET id = 99, headword = '학습', hw_norm = '학습', rank = 90, gloss = 'study; learning'; INSERT INTO entries SELECT * FROM t;").unwrap();
    let core = modernize(base);
    // 공부 "study; studies" -> 학습 "study; learning" (same first gloss item, both nouns)
    let r = similar_words(&[&core], "krdict", 11, 8).unwrap();
    assert_eq!(r.iter().map(|x| x.headword.as_str()).collect::<Vec<_>>(), ["학습"]);
    // 공부하다 "to study" is a verb: the nouns are not offered
    assert!(similar_words(&[&core], "krdict", 10, 8).unwrap().is_empty());
    // other dictionaries' 학교 entries are the same word, not a similar one
    assert!(similar_words(&[&core], "krdict", 1, 8).unwrap().is_empty());
    // unknown entry, and packs without gloss_terms
    assert!(similar_words(&[&core], "krdict", 999, 8).unwrap().is_empty());
    assert!(similar_words(&[&build_core()], "krdict", 11, 8).unwrap().is_empty());
}

// ---- games ---------------------------------------------------------------------------------

#[test]
fn game_words_by_level() {
    let core = build_core();
    let packs = [&core];
    let w = game_words(&packs, 1, 50).unwrap();
    assert!(w.len() >= 10, "{}", w.len());
    assert!(w.iter().all(|x| x.level == Some(1) && x.source == "krdict" && !x.gloss.is_empty()));
    // content words only: no endings
    assert!(w.iter().all(|x| x.pos.as_deref() != Some("ending")));
    assert!(w.iter().any(|x| !x.examples.is_empty()));
    // contractions are left out (샘 = 선생님의 준말)
    assert!(w.iter().all(|x| x.headword != "샘"), "{w:?}");
    assert!(game_words(&packs, 9, 10).unwrap().is_empty());
}

#[test]
fn game_words_for_headwords_prefers_krdict() {
    let core = build_core();
    let w = game_words_for(&[&core], &["학교".into(), "없는말".into(), "사랑".into()]).unwrap();
    assert_eq!(w.iter().map(|x| x.headword.as_str()).collect::<Vec<_>>(), ["학교", "사랑"]);
    assert_eq!(w[0].source, "krdict");
}

#[test]
fn word_chain_moves_and_checks() {
    let core = build_core();
    let packs = [&core];
    // 학교 -> a noun starting with 교? none in the fixture; 학 -> 학교, 학생, 학년 (not 학 itself: one syllable)
    let c = chain_candidates(&packs, &["학".into()], &["학교".into()], 10).unwrap();
    let hws: Vec<&str> = c.iter().map(|x| x.headword.as_str()).collect();
    assert!(hws.contains(&"학생") && hws.contains(&"학년"), "{hws:?}");
    assert!(!hws.contains(&"학교") && !hws.contains(&"학"), "{hws:?}");
    assert!(c.iter().all(|x| x.pos.as_deref() == Some("noun")));
    // a verb is not a noun; a one-syllable word does not count
    assert!(chain_check(&packs, "학생").unwrap().is_some());
    assert!(chain_check(&packs, "가다").unwrap().is_none());
    assert!(chain_check(&packs, "학").unwrap().is_none());
}

// ---- hanja for English results (`fill_hanja`) ------------------------------------------------

/// core: kengdic rows without hanja + krdict words (English glosses = evidence of meaning);
/// stdict: hanja for the same spellings, Korean definitions only.
fn hanja_fixture() -> (PackDb, PackDb) {
    const CORE_H: &[E] = &[
        e(1, "선물", Some("膳物"), "noun", "krdict", Some(1), 100, "gift; present", &[]),
        e(2, "계약", Some("契約"), "noun", "krdict", Some(2), 110, "contract; agreement", &[]),
        e(3, "가게", None, "noun", "krdict", Some(1), 120, "store; shop", &[]),
        e(4, "배", None, "noun", "krdict", Some(1), 130, "ship; pear; belly", &[]),
        e(5, "가다", None, "verb", "krdict", Some(1), 140, "to go", &[]),
        e(6, "사랑", None, "noun", "krdict", Some(1), 150, "love", &[]),
        e(7, "선물환", Some("先物換"), "noun", "krdict", Some(6), 160, "forward exchange", &[]),
        e(20, "선물 가게", None, "phrase", "kengdic", None, 9000, "gift shop", &[]),
        e(21, "선물 계약", None, "phrase", "kengdic", None, 9000, "forward contract", &[]),
        e(22, "선물", None, "noun", "kengdic", None, 9000, "souvenir", &[]),
        e(23, "선물로 주다", None, "phrase", "kengdic", None, 9000, "to give as a gift", &[]),
        e(24, "배로 가다", None, "phrase", "kengdic", None, 9000, "to go by ship", &[]),
        e(25, "도서관학", None, "noun", "kengdic", None, 9000, "library science", &[]),
        e(26, "마두", None, "noun", "kengdic", None, 9000, "horsepox", &[]),
        e(27, "선물", None, "noun", "kengdic", None, 9000, "futures", &[]),
    ];
    const STDICT_H: &[E] = &[
        e(1, "선물", Some("先物"), "noun", "stdict", None, 9100, "장래의 일정한 시기에 현품을 넘겨준다는 조건으로 매매 계약을 하는 거래 종목.", &[]),
        e(2, "선물", Some("膳物"), "noun", "stdict", None, 9100, "남에게 어떤 물건 따위를 선사함.", &[]),
        e(3, "가게", None, "noun", "stdict", None, 9110, "작은 규모로 물건을 파는 집.", &[]),
        e(4, "배로", Some("焙爐"), "noun", "stdict", None, 9120, "불을 담아 두는 그릇.", &[]),
        e(5, "도서관학", Some("圖書館學"), "noun", "stdict", None, 9130, "도서관에 관한 학문.", &[]),
        e(6, "마두", Some("馬頭"), "noun", "stdict", None, 9140, "역마에 관한 일을 맡아보던 사람.", &[]),
        e(7, "사랑", Some("舍廊"), "noun", "stdict", None, 9150, "집의 안채와 떨어져 있는 바깥주인의 거처.", &[]),
        e(8, "선물거래", Some("先物去來"), "noun", "stdict", None, 9160, "futures trading", &[]),
    ];
    let open = |id: &str, items: &[E]| {
        let c = Conn::open_memory().unwrap();
        c.exec(SCHEMA).unwrap();
        insert(&c, id, items);
        PackDb::new(id, c).unwrap()
    };
    (open("core", CORE_H), open("stdict", STDICT_H))
}

/// The hanja `fill_hanja` gives each fixture row, by core id.
fn filled(packs: &[&PackDb], ids: &[i64]) -> Vec<Option<String>> {
    let mut rows: Vec<ResultRow> = ids
        .iter()
        .map(|id| {
            let r = &packs[0].conn.query(&format!("SELECT {COLS} FROM entries e WHERE e.id = ?1"), &[(*id).into()]).unwrap()[0];
            result_row("core", r, Some("fts"))
        })
        .collect();
    fill_hanja(packs, &mut rows).unwrap();
    rows.into_iter().map(|r| r.hanja).collect()
}

/// The guess itself (kept for reference; switched off in search, see [`SEARCH_FILL_HANJA`]).
#[test]
fn english_rows_take_hanja_by_meaning() {
    let (core, st) = hanja_fixture();
    let packs = [&core, &st];
    let h = |id| filled(&packs, &[id]).remove(0);
    // a part with several hanja takes the one whose words share the row's English
    assert_eq!(h(20).as_deref(), Some("膳物 가게"), "gift shop");
    assert_eq!(h(21).as_deref(), Some("先物 契約"), "forward contract");
    assert_eq!(h(27).as_deref(), Some("先物"), "futures");
    // the only reading of a longer word needs no evidence
    assert_eq!(h(25).as_deref(), Some("圖書館學"));
    // ambiguous without English evidence: nothing
    assert_eq!(h(22), None, "선물 'souvenir'");
    // a part with a particle: not a dictionary word (선물로), or a word that is also noun +
    // particle (배로 焙爐 / 배 + 로)
    assert_eq!(h(23), None);
    assert_eq!(h(24), None);
    // a two-syllable word whose only listed hanja may be a homograph (馬頭; horsepox is 馬痘)
    assert_eq!(h(26), None);
    // krdict marks its Sino words: its rows without hanja are native words (사랑 is not 舍廊)
    assert_eq!(h(6), None);
    assert_eq!(h(3), None);
    // already written rows are left as they are
    assert_eq!(h(1).as_deref(), Some("膳物"));
}

#[test]
fn reading_needs_a_clear_margin() {
    use Reading::*;
    assert_eq!(choose_reading(&[0], None, true), Hanja(0)); // lone reading of a safe word
    assert_eq!(choose_reading(&[0], None, false), Undecided);
    assert_eq!(choose_reading(&[1], None, false), Hanja(0));
    assert_eq!(choose_reading(&[2, 1], None, false), Hanja(0));
    assert_eq!(choose_reading(&[0, 1], None, true), Hanja(1));
    assert_eq!(choose_reading(&[1, 1], None, true), Undecided);
    assert_eq!(choose_reading(&[3, 2], None, true), Undecided);
    assert_eq!(choose_reading(&[0, 0], None, true), Undecided);
    // a native word of the same spelling competes like any reading
    assert_eq!(choose_reading(&[0], Some(1), true), Bare);
    assert_eq!(choose_reading(&[2], Some(1), true), Hanja(0));
    assert_eq!(choose_reading(&[1], Some(1), true), Undecided);
}

#[test]
fn generic_english_is_no_evidence() {
    let w = en_words("to make something; a thing or a person; state of things");
    assert!(w.is_empty(), "{w:?}");
    let w = en_words("Futures contracts; a gift");
    assert_eq!(w, ["future", "contract", "gift"].iter().map(|s| s.to_string()).collect());
}

/// Packs for the real-data checks: `$KDICT_PACKS` (a folder of unpacked `<pack>.sqlite`), else
/// the pipeline's output folder.
fn real_packs_dir() -> std::path::PathBuf {
    std::env::var_os("KDICT_PACKS")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../pipeline/out"))
}

/// Audit of `fill_hanja` on real data: every English-result row that got its hanja from another
/// pack, with each reading's evidence (shared/all English words) per part, one tab-separated line
/// per row on stdout. Queries one per line in `$KDICT_AUDIT_QUERIES`:
/// `KDICT_PACKS=dir KDICT_AUDIT_QUERIES="$(cat q.txt)" cargo test --release -p kdict-core --lib hanja_fill_audit -- --ignored --nocapture`
#[test]
#[ignore]
fn hanja_fill_audit() {
    let dir = real_packs_dir();
    let packs = open_cold(&dir);
    if packs.is_empty() {
        eprintln!("skipping: no packs in {}", dir.display());
        return;
    }
    let refs: Vec<&PackDb> = packs.iter().collect();
    let queries = std::env::var("KDICT_AUDIT_QUERIES").unwrap_or_default();
    let mut n = 0;
    for q in queries.lines().map(str::trim).filter(|q| !q.is_empty() && !q.starts_with('#')) {
        let r = search(&refs, q, None).unwrap();
        for row in &r.rows {
            let Some(h) = row.hanja.as_deref().filter(|h| !h.is_empty()) else { continue };
            let p = refs.iter().find(|p| p.id == row.pack).unwrap();
            let orig = p.conn.query("SELECT hanja FROM entries WHERE id = ?1", &[row.id.into()]).unwrap()[0].text(0);
            if orig.is_some_and(|o| !o.is_empty()) {
                continue;
            }
            // per part: each hanja reading with its evidence count, the native reading if any
            let mut keys: Vec<String> = row.headword.split_whitespace().map(norm_headword).collect();
            keys.push(row.hw_norm.clone());
            let sp = Spellings::read(&refs, &keys).unwrap();
            let words = en_words(row.gloss.as_deref().unwrap_or(""));
            let mut why: Vec<String> = Vec::new();
            for k in &keys {
                let Some(c) = sp.hanja.get(k) else { continue };
                let mut s: Vec<String> = c
                    .iter()
                    .map(|(_, b)| {
                        let ev = hanja_english(&refs, b).unwrap();
                        let mut m: Vec<&String> = ev.intersection(&words).collect();
                        m.sort();
                        format!("{b}={}/{}{m:?}", m.len(), ev.len())
                    })
                    .collect();
                if let Some(ev) = sp.native.get(k) {
                    s.push(format!("native={}", ev.intersection(&words).count()));
                }
                why.push(format!("{k}: {}", s.join(" ")));
            }
            n += 1;
            println!("{q}\t{}\t{}\t{}\t{h}\t{}", row.source, row.headword, row.gloss.as_deref().unwrap_or(""), why.join(" | "));
        }
    }
    eprintln!("{n} rows filled");
}
