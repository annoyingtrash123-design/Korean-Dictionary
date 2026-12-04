//! Guards for `pipeline/data/example_en.tsv` (AI English for krdict example sentences) and for its staging
//! file `example_en_idioms.tsv` (the 속담/성어 examples; a sixth `review` column, draft until approved).
//! Each check here is a mistake that actually happened in review and was fixed in bulk; the test
//! keeps it from coming back with the next batch (CLAUDE.md: every recurring mistake becomes a check).

const TSV: &str = include_str!("../data/example_en.tsv");
const STAGING: &str = include_str!("../data/example_en_idioms.tsv");

/// Recurring krdict character names -> accepted English romanisations (lower-case, no hyphen).
const NAMES: &[(&str, &[&str])] = &[
    ("지수", &["jisu", "jisoo"]),
    ("승규", &["seunggyu", "seungkyu"]),
    ("민준", &["minjun", "minjoon"]),
    ("유민", &["yumin"]),
    ("영수", &["yeongsu", "youngsu", "yeongsoo", "youngsoo"]),
    ("민수", &["minsu", "minsoo"]),
    ("지영", &["jiyeong", "jiyoung"]),
];
/// Particles after a name or a pronoun: "승규는", "그에게", "그 사람"(space) …
const PARTICLES: &[&str] = &["이는", "이가", "이의", "이를", "이와", "이도", "이에게", "는", "가", "와", "과", "에게", "의", "도", "를", "을", "랑", "하고", "야", "씨", "한테", " "];
const HE: &[&str] = &["he", "him", "his", "himself", "man", "men", "boy", "gentleman"];
const SHE: &[&str] = &["she", "her", "hers", "herself", "woman", "women", "girl", "lady", "female"];

/// Lower-case English words with hyphens and apostrophes dropped ("Seung-gyu's" -> "seunggyus", "seunggyu").
fn words(en: &str) -> Vec<String> {
    let mut out = Vec::new();
    for w in en.split(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '\'' || c == '’')) {
        let w: String = w.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '\'' || *c == '’').collect::<String>().to_ascii_lowercase();
        if w.is_empty() {
            continue;
        }
        if let Some((stem, _)) = w.split_once(['\'', '’']) {
            out.push(stem.to_string());
        }
        out.push(w.replace(['\'', '’'], ""));
    }
    out
}

/// `word` used as a word of its own in Korean: at the start or after a space, followed by a particle.
fn ko_word(ko: &str, word: &str) -> bool {
    ko.match_indices(word).any(|(i, _)| {
        let before_ok = i == 0 || ko[..i].ends_with([' ', '\n', '‘', '“', '"', '(']);
        let rest = &ko[i + word.len()..];
        before_ok && PARTICLES.iter().any(|p| rest.starts_with(p))
    })
}

/// Hangul syllables left untranslated (lone jamo such as ‘ㅎ’ are fine: sentences about the alphabet).
fn has_hangul(s: &str) -> bool {
    s.chars().any(|c| ('\u{AC00}'..='\u{D7A3}').contains(&c))
}

struct Row<'a> {
    line: usize,
    key: (&'a str, &'a str, &'a str),
    ko: &'a str,
    en: &'a str,
}

/// Rows of one file (`cols` tab-separated fields each). A dialogue's turns are joined by a literal `\n`.
fn rows_of(tsv: &'static str, cols: usize) -> Vec<Row<'static>> {
    tsv.lines()
        .enumerate()
        .filter(|(_, l)| !l.is_empty() && !l.starts_with('#'))
        .map(|(n, l)| {
            let f: Vec<&str> = l.split('\t').collect();
            assert_eq!(f.len(), cols, "line {}: expected {cols} tab-separated fields", n + 1);
            // a dialogue's turns are joined by a literal `\n` in the files: check them as the real newline
            let leak = |s: &str| -> &'static str { Box::leak(s.replace("\\n", "\n").into_boxed_str()) };
            Row { line: n + 1, key: (f[0], f[1], f[2]), ko: leak(f[3]), en: leak(f[4]) }
        })
        .collect()
}

/// The reviewed file and the staging file: the checks below apply to both.
fn rows() -> Vec<Row<'static>> {
    let mut v = rows_of(TSV, 5);
    v.extend(rows_of(STAGING, 6));
    v
}

/// Every problem in one message (at most 40 shown), so a bad batch is fixed in one pass.
fn report(what: &str, bad: Vec<String>) {
    assert!(bad.is_empty(), "{} rows: {what}\n{}", bad.len(), bad.iter().take(40).cloned().collect::<Vec<_>>().join("\n"));
}

#[test]
fn rows_are_well_formed_and_unique() {
    assert!(rows_of(TSV, 5).len() > 40_000, "example_en.tsv has only {} rows", rows_of(TSV, 5).len());
    let rs = rows();
    let mut seen = std::collections::HashSet::new();
    let mut bad = Vec::new();
    for r in &rs {
        // krdict gives a family of expressions one id (한 귀로 흘리다, 한 입 건너 두 입… are all 73278): the example's
        // Korean is part of the key
        if !seen.insert((r.key, r.ko)) {
            bad.push(format!("line {}: duplicate key {:?}", r.line, r.key));
        }
        if r.en.trim().is_empty() || r.ko.trim().is_empty() {
            bad.push(format!("line {}: empty field", r.line));
        }
        if has_hangul(r.en) {
            bad.push(format!("line {}: Hangul left in the English: {}", r.line, r.en));
        }
    }
    report("malformed", bad);
}

#[test]
fn names_match_the_korean() {
    let mut bad = Vec::new();
    for r in rows() {
        let ko = r.ko.replace("영수증", ""); // 영수증 "receipt" is not the name 영수
        let ws = words(r.en);
        for (name, en_forms) in NAMES {
            let in_en = ws.iter().any(|w| en_forms.contains(&w.as_str()));
            if in_en && !ko.contains(name) {
                bad.push(format!("line {}: English names {name}, the Korean doesn't: {} | {}", r.line, r.ko, r.en));
            }
            // 지수 is also "index"/"exponent", so only checked one way
            if *name != "지수" && ko_word(&ko, name) && !in_en {
                bad.push(format!("line {}: Korean has {name}, the English lacks it: {} | {}", r.line, r.ko, r.en));
            }
        }
    }
    report("name mismatch (invented, dropped or substituted names)", bad);
}

#[test]
fn he_and_she_pronouns_are_kept() {
    let mut bad = Vec::new();
    for r in rows() {
        let ws = words(r.en);
        let any = |set: &[&str]| ws.iter().any(|w| set.contains(&w.as_str()));
        // the pronoun form itself must start a word: "개그를" (gag) after a demonstrative "그 개그맨" is not 그를
        let starts_word = |p: &str| r.ko.match_indices(p).any(|(i, _)| i == 0 || r.ko[..i].ends_with([' ', '\n', '‘', '“', '"', '(']));
        if ["그는", "그가", "그의", "그를", "그에게", "그와", "그도", "그한테"].iter().any(|p| starts_word(p)) && !any(HE) {
            bad.push(format!("line {}: 그 (he) without he/him/his: {} | {}", r.line, r.ko, r.en));
        }
        if r.ko.contains("그녀") && !any(SHE) {
            bad.push(format!("line {}: 그녀 (she) without she/her: {} | {}", r.line, r.ko, r.en));
        }
    }
    report("pronoun 그/그녀 not rendered as he/she", bad);
}

/// The stock characters have a fixed sex in house style (승규/민준 he, 지수/유민 she); a random audit found them
/// rendered as singular "they" (80 rows fixed). A row naming exactly one of them whose English still has a they-form
/// must be listed in `pronoun_they_ok.tsv` (reviewed: the pronoun means something or someone else).
#[test]
fn named_people_are_not_they() {
    const OK: &str = include_str!("../data/pronoun_they_ok.tsv");
    const THEY: &[&str] = &["they", "them", "their", "theirs", "themselves", "themself"];
    let ok: std::collections::HashSet<(&str, &str, &str)> = OK
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|l| { let f: Vec<&str> = l.split('\t').collect(); (f[0], f[1], f[2]) })
        .collect();
    let mut bad = Vec::new();
    for r in rows() {
        let named = ["지수", "유민", "승규", "민준"].iter().filter(|n| r.ko.contains(*n)).count();
        let en = r.en.replace("They say", "").replace("they say", "");
        if named == 1 && words(&en).iter().any(|w| THEY.contains(&w.as_str())) && !ok.contains(&r.key) {
            bad.push(format!("line {}: they-form for a named person? fix it, or list the row in pronoun_they_ok.tsv: {} | {}", r.line, r.ko, r.en));
        }
    }
    report("승규/민준 = he, 지수/유민 = she, not they", bad);
}

/// Titles and forms of address, a recurring screening finding (51 rows fixed in bulk, 2026-12): 사장 is the company
/// president (not boss/CEO), 부장/과장 are department head/section chief (not manager), 의원 a lawmaker (not Congressman),
/// 아저씨/아주머니 a man/woman (not uncle/aunt unless kin), and N 씨 is plain N (no Mr./Ms.). Reviewed exceptions:
/// `titles_ok.tsv`.
#[test]
fn titles_follow_house_conventions() {
    const OK: &str = include_str!("../data/titles_ok.tsv");
    let ok: std::collections::HashSet<(&str, &str, &str)> = OK
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|l| { let f: Vec<&str> = l.split('\t').collect(); (f[0], f[1], f[2]) })
        .collect();
    let rules: &[(&str, &[&str])] = &[
        ("사장", &["boss", "bosses", "ceo", "ceos"]),
        ("아저씨", &["uncle", "uncles"]),
        ("아주머니", &["aunt", "aunts", "auntie"]),
        ("의원", &["congressman", "congresswoman", "congressmen"]),
        ("부장", &["manager"]),
        ("과장", &["manager"]),
        (" 씨", &["mr", "mrs", "ms", "miss"]),
    ];
    let mut bad = Vec::new();
    for r in rows() {
        if ok.contains(&r.key) {
            continue;
        }
        let en = r.en.replace("Assistant Manager", "").replace("assistant manager", "");
        let ws = words(&en);
        for (ko, en_words) in rules {
            if r.ko.contains(ko) && ws.iter().any(|w| en_words.contains(&w.as_str())) {
                bad.push(format!("line {}: {} rendered as {:?}? fix it, or list the row in titles_ok.tsv: {} | {}", r.line, ko.trim(), en_words, r.ko, r.en));
            }
        }
    }
    report("title / form-of-address conventions", bad);
}

#[test]
fn the_checks_catch_known_mistakes() {
    // names
    assert!(words("Seung-gyu's bag").contains(&"seunggyu".to_string()));
    assert!(ko_word("승규는 웃었다.", "승규"));
    assert!(!ko_word("영수하였습니다", "영수"));
    // pronouns: the 'they' rendering that slipped through review must fail
    let ws = words("They counted the money in their wallet.");
    assert!(!ws.iter().any(|w| HE.contains(&w.as_str())));
    assert!(ko_word("그는 지갑 속에 있는 돈을 헤아려 보았다.", "그"));
    assert!(!ko_word("그때 비가 왔다.", "그"));
    // a demonstrative 그 does not make 그를 out of 개그를
    let r = "그 개그맨은 개그를 많이 한다.";
    assert!(!["그는", "그를"].iter().any(|p| r.match_indices(p).any(|(i, _)| i == 0 || r[..i].ends_with(' '))));
}

/// The staging file: a review column that is `draft` or `approved...`, keys that do not collide with the reviewed
/// file, and a dialogue whose English has the same turns (the same number of `\n`) as the Korean.
#[test]
fn staging_rows_are_drafts_or_approved_and_keep_dialogue_turns() {
    let main: std::collections::HashSet<_> = rows_of(TSV, 5).iter().map(|r| (r.key, r.ko)).collect();
    let mut bad = Vec::new();
    for (n, l) in STAGING.lines().enumerate().filter(|(_, l)| !l.is_empty() && !l.starts_with('#')) {
        let f: Vec<&str> = l.split('\t').collect();
        if !(f[5] == "draft" || f[5].starts_with("approved")) {
            bad.push(format!("line {}: review {:?} (draft | approved...)", n + 1, f[5]));
        }
        if main.contains(&((f[0], f[1], f[2]), f[3])) {
            bad.push(format!("line {}: key {:?} is in example_en.tsv already", n + 1, (f[0], f[1], f[2])));
        }
        if f[3].matches("\\n").count() != f[4].matches("\\n").count() {
            bad.push(format!("line {}: the English has other turns than the Korean: {} | {}", n + 1, f[3], f[4]));
        }
        if f[4].contains(['\r']) || f[4].trim() != f[4] {
            bad.push(format!("line {}: stray whitespace in the English", n + 1));
        }
    }
    report("staging file", bad);
}
