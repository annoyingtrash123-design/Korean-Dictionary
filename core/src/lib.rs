//! `kdict-core`: the engine of the offline Korean-English dictionary PWA.
//!
//! * [`hangul`] - syllable compose/decompose and batchim helpers;
//! * [`deconjugate`] - inflected word -> dictionary-form candidates, grammar hints;
//! * [`texts`] - the Reader library pack (`listTexts`, `getText`);
//! * [`sql`] - small SQLite abstraction (rusqlite natively, sqlite-wasm-rs in the browser);
//! * [`search`] - script-aware search and all query logic (plain Rust, natively testable);
//! * `db`, `import` (wasm only) - OPFS sahpool storage and streaming pack import;
//! * the `Engine` class below - the wasm-bindgen API used by the web worker.

pub mod deconjugate;
pub mod hangul;
pub mod oldhangul;
pub mod packfile;
pub mod search;
pub mod sql;
pub mod texts;

#[cfg(target_arch = "wasm32")]
mod db;
#[cfg(target_arch = "wasm32")]
mod import;

#[cfg(target_arch = "wasm32")]
mod wasm_api {
    use crate::db::Store;
    use crate::import::Importers;
    use crate::search;
    use serde::{Deserialize, Serialize};
    use std::cell::RefCell;
    use wasm_bindgen::prelude::*;

    #[derive(Deserialize)]
    struct SearchOpts {
        #[serde(default)]
        packs: Vec<String>,
        #[serde(default)]
        limit: Option<usize>,
    }

    fn js_err(e: impl std::fmt::Display) -> JsError {
        JsError::new(&e.to_string())
    }

    /// Plain JS objects (not Maps), `None` as `null`.
    fn to_js<T: Serialize>(v: &T) -> Result<JsValue, JsError> {
        v.serialize(&serde_wasm_bindgen::Serializer::json_compatible()).map_err(js_err)
    }

    #[derive(Default)]
    struct State {
        store: Option<Store>,
        imports: Importers,
    }

    /// The dictionary engine. One instance per worker; call `init()` first.
    #[wasm_bindgen]
    pub struct Engine {
        state: RefCell<State>,
    }

    impl Engine {
        fn with_store<T>(&self, f: impl FnOnce(&Store) -> Result<T, JsError>) -> Result<T, JsError> {
            let st = self.state.borrow();
            match st.store.as_ref() {
                Some(s) => f(s),
                None => Err(JsError::new("engine not initialised: call init() first")),
            }
        }
    }

    #[wasm_bindgen]
    impl Engine {
        #[wasm_bindgen(constructor)]
        pub fn new() -> Engine {
            console_error_panic_hook::set_once();
            Engine { state: RefCell::new(State::default()) }
        }

        /// Install the OPFS sahpool VFS and open the packs already stored. Idempotent.
        pub async fn init(&self) -> Result<(), JsError> {
            if self.state.borrow().store.is_some() {
                return Ok(());
            }
            let store = Store::open().await.map_err(js_err)?;
            let mut st = self.state.borrow_mut();
            if st.store.is_none() {
                st.store = Some(store);
            }
            Ok(())
        }

        /// `{id, version, bytes}[]`
        #[wasm_bindgen(js_name = installedPacks)]
        pub async fn installed_packs(&self) -> Result<JsValue, JsError> {
            self.with_store(|s| to_js(&s.installed_packs()))
        }

        #[wasm_bindgen(js_name = beginImport)]
        pub async fn begin_import(&self, pack_id: String, total_bytes: f64) -> Result<(), JsError> {
            if !(total_bytes >= 0.0 && total_bytes.fract() == 0.0) {
                return Err(JsError::new("totalBytes must be a non-negative integer"));
            }
            let mut st = self.state.borrow_mut();
            let State { store, imports } = &mut *st;
            let store = store.as_mut().ok_or_else(|| JsError::new("engine not initialised: call init() first"))?;
            imports.begin(store, &pack_id, total_bytes as u64).map_err(js_err)
        }

        #[wasm_bindgen(js_name = writeChunk)]
        pub async fn write_chunk(&self, pack_id: String, bytes: js_sys::Uint8Array) -> Result<(), JsError> {
            self.state.borrow_mut().imports.write(&pack_id, &bytes).map_err(js_err)
        }

        #[wasm_bindgen(js_name = finishImport)]
        pub async fn finish_import(&self, pack_id: String, version: String, sha256: Option<String>) -> Result<(), JsError> {
            let mut st = self.state.borrow_mut();
            let State { store, imports } = &mut *st;
            let store = store.as_mut().ok_or_else(|| JsError::new("engine not initialised: call init() first"))?;
            imports.finish(store, &pack_id, &version, sha256.as_deref()).map_err(js_err)
        }

        #[wasm_bindgen(js_name = deletePack)]
        pub async fn delete_pack(&self, pack_id: String) -> Result<(), JsError> {
            let mut st = self.state.borrow_mut();
            let State { store, imports } = &mut *st;
            let store = store.as_mut().ok_or_else(|| JsError::new("engine not initialised: call init() first"))?;
            imports.abort(&pack_id);
            store.remove_pack(&pack_id).map_err(js_err)
        }

        /// Run background warm-up step `step` over the given packs; resolves to whether more steps remain.
        pub async fn warm(&self, step: u32, packs: JsValue) -> Result<bool, JsError> {
            let ids: Vec<String> = serde_wasm_bindgen::from_value(packs).unwrap_or_default();
            self.with_store(|s| {
                let packs = if ids.is_empty() { s.all() } else { s.select(&ids) };
                Ok(search::warm_step(&packs, step as usize))
            })
        }

        /// Diagnostics log (startup file discovery, pack swaps) for troubleshooting.
        pub fn diagnostics(&self) -> String {
            crate::db::diag_dump()
        }

        /// `search(query, {packs, limit?}) -> SearchResult`
        pub async fn search(&self, query: String, opts: JsValue) -> Result<JsValue, JsError> {
            let opts: SearchOpts = if opts.is_undefined() || opts.is_null() {
                SearchOpts { packs: vec![], limit: None }
            } else {
                serde_wasm_bindgen::from_value(opts).map_err(js_err)?
            };
            self.with_store(|s| {
                let packs = if opts.packs.is_empty() { s.all() } else { s.select(&opts.packs) };
                to_js(&search::search(&packs, &query, opts.limit).map_err(js_err)?)
            })
        }

        /// `lookupInText(text, offset, {packs, limit?}) -> {match, start, end, rows, hanja?, deconj?}`
        /// Reader lookup around a UTF-16 offset of `text` (Hangul eojeol incl. old spelling / 옛말,
        /// or the longest hanja word; see `search::lookup_in_text`).
        #[wasm_bindgen(js_name = lookupInText)]
        pub async fn lookup_in_text(&self, text: String, offset: f64, opts: JsValue) -> Result<JsValue, JsError> {
            let opts: SearchOpts = if opts.is_undefined() || opts.is_null() {
                SearchOpts { packs: vec![], limit: None }
            } else {
                serde_wasm_bindgen::from_value(opts).map_err(js_err)?
            };
            let offset = if offset.is_finite() && offset > 0.0 { offset as usize } else { 0 };
            self.with_store(|s| {
                let packs = if opts.packs.is_empty() { s.all() } else { s.select(&opts.packs) };
                to_js(&search::lookup_in_text(&packs, &text, offset, opts.limit).map_err(js_err)?)
            })
        }

        /// `TextSummary[]` of the Reader library (`texts` pack); `[]` when it is not installed.
        /// Catalogue texts not yet in the Reader library (`[]` without the pack).
        #[wasm_bindgen(js_name = pendingTexts)]
        pub async fn pending_texts(&self) -> Result<JsValue, JsError> {
            self.with_store(|s| to_js(&crate::texts::pending_texts(s.texts_pack()).map_err(js_err)?))
        }

        #[wasm_bindgen(js_name = listTexts)]
        pub async fn list_texts(&self) -> Result<JsValue, JsError> {
            self.with_store(|s| to_js(&crate::texts::list_texts(s.texts_pack()).map_err(js_err)?))
        }

        /// `TextDoc | null`: one library text with its paragraphs.
        #[wasm_bindgen(js_name = getText)]
        pub async fn get_text(&self, id: String) -> Result<JsValue, JsError> {
            self.with_store(|s| to_js(&crate::texts::get_text(s.texts_pack(), &id).map_err(js_err)?))
        }

        #[wasm_bindgen(js_name = entriesByHeadword)]
        pub async fn entries_by_headword(&self, hw: String, packs: Vec<String>) -> Result<JsValue, JsError> {
            self.with_store(|s| to_js(&search::entries_by_headword(&s.select(&packs), &hw).map_err(js_err)?))
        }

        /// `Entry | null`
        pub async fn entry(&self, source: String, id: f64) -> Result<JsValue, JsError> {
            self.with_store(|s| to_js(&search::entry(&s.all(), &source, id as i64).map_err(js_err)?))
        }

        #[wasm_bindgen(js_name = hanjaChar)]
        pub async fn hanja_char(&self, ch: String) -> Result<JsValue, JsError> {
            self.with_store(|s| to_js(&search::hanja_char(&s.all(), &ch).map_err(js_err)?))
        }

        #[wasm_bindgen(js_name = wordsWithHanja)]
        pub async fn words_with_hanja(&self, ch: String, limit: u32, offset: u32) -> Result<JsValue, JsError> {
            self.with_store(|s| {
                to_js(&search::words_with_hanja(&s.all(), &ch, limit as usize, offset as usize).map_err(js_err)?)
            })
        }

        #[wasm_bindgen(js_name = similarWords)]
        pub async fn similar_words(&self, source: String, id: f64, limit: u32) -> Result<JsValue, JsError> {
            self.with_store(|s| {
                to_js(&search::similar_words(&s.all(), &source, id as i64, limit as usize).map_err(js_err)?)
            })
        }

        /// Games: `limit` random quiz words of a krdict level (1–3) as `GameWord[]`.
        #[wasm_bindgen(js_name = gameWords)]
        pub async fn game_words(&self, level: u32, limit: u32) -> Result<JsValue, JsError> {
            self.with_store(|s| to_js(&search::game_words(&s.all(), level as i64, limit as usize).map_err(js_err)?))
        }

        /// Games: the best quiz entry for each headword, in order (recent lookups, Reader words).
        #[wasm_bindgen(js_name = gameWordsFor)]
        pub async fn game_words_for(&self, headwords: Vec<String>) -> Result<JsValue, JsError> {
            self.with_store(|s| to_js(&search::game_words_for(&s.all(), &headwords).map_err(js_err)?))
        }

        /// 끝말잇기: nouns starting with any of `starts`, skipping `used`.
        #[wasm_bindgen(js_name = chainCandidates)]
        pub async fn chain_candidates(&self, starts: Vec<String>, used: Vec<String>, limit: u32) -> Result<JsValue, JsError> {
            self.with_store(|s| to_js(&search::chain_candidates(&s.all(), &starts, &used, limit as usize).map_err(js_err)?))
        }

        /// 끝말잇기: the noun entry for a played word, or null.
        #[wasm_bindgen(js_name = chainCheck)]
        pub async fn chain_check(&self, word: String) -> Result<JsValue, JsError> {
            self.with_store(|s| to_js(&search::chain_check(&s.all(), &word).map_err(js_err)?))
        }

        pub async fn sentences(&self, text: String, limit: u32) -> Result<JsValue, JsError> {
            self.with_store(|s| to_js(&search::sentences(&s.all(), &text, limit as usize).map_err(js_err)?))
        }

        /// Reviewed meaning tags of a headword's sentences (Sents tab, homographs): [{ko, meaning}].
        #[wasm_bindgen(js_name = sentenceMeanings)]
        pub async fn sentence_meanings(&self, headword: String) -> Result<JsValue, JsError> {
            self.with_store(|s| to_js(&search::sentence_meanings(&s.all(), &headword).map_err(js_err)?))
        }

        #[wasm_bindgen(js_name = grammarList)]
        pub async fn grammar_list(&self) -> Result<JsValue, JsError> {
            self.with_store(|s| to_js(&search::grammar_list(&s.all()).map_err(js_err)?))
        }

        /// Reviewed grammar mini-lessons of a grammar entry (empty when it has none or the pack predates them).
        #[wasm_bindgen(js_name = grammarLessons)]
        pub async fn grammar_lessons(&self, source: String, id: f64) -> Result<JsValue, JsError> {
            self.with_store(|s| to_js(&search::grammar_lessons(&s.all(), &source, id as i64).map_err(js_err)?))
        }

        /// The "Chinese & English" block of a 성어 (CC-CEDICT chengyu + reviewed English equivalent) by its hanja; null when none.
        #[wasm_bindgen(js_name = seongeoZh)]
        pub async fn seongeo_zh(&self, hanja: String) -> Result<JsValue, JsError> {
            self.with_store(|s| to_js(&search::seongeo_zh(&s.all(), &hanja).map_err(js_err)?))
        }

        #[wasm_bindgen(js_name = wordOfDay)]
        pub async fn word_of_day(&self, date: String) -> Result<JsValue, JsError> {
            self.with_store(|s| to_js(&search::word_of_day(&s.all(), &date).map_err(js_err)?))
        }

        /// Home page: today's curriculum words / grammar and idiom for day number `day`.
        pub async fn home(&self, day: u32) -> Result<JsValue, JsError> {
            self.with_store(|s| to_js(&search::home(&s.all(), day).map_err(js_err)?))
        }

        /// Study lists: counts per curriculum level and topic category (empty without the tables).
        #[wasm_bindgen(js_name = studyOverview)]
        pub async fn study_overview(&self) -> Result<JsValue, JsError> {
            self.with_store(|s| to_js(&search::study_overview(&s.all()).map_err(js_err)?))
        }

        /// Study lists: a page of the curriculum's words of `level`, in the official order.
        #[wasm_bindgen(js_name = studyWords)]
        pub async fn study_words(&self, level: u32, limit: u32, offset: u32) -> Result<JsValue, JsError> {
            self.with_store(|s| to_js(&search::study_words(&s.all(), level as i64, limit as usize, offset as usize).map_err(js_err)?))
        }

        /// Study lists: the curriculum's grammar patterns of `level`.
        #[wasm_bindgen(js_name = studyGrammar)]
        pub async fn study_grammar(&self, level: u32) -> Result<JsValue, JsError> {
            self.with_store(|s| to_js(&search::study_grammar(&s.all(), level as i64).map_err(js_err)?))
        }

        /// Study lists: a page of a topic's words (`category` full or top-level), by level then 가나다 or 가나다 only.
        #[wasm_bindgen(js_name = studyTopicWords)]
        pub async fn study_topic_words(&self, category: String, by_level: bool, limit: u32, offset: u32) -> Result<JsValue, JsError> {
            self.with_store(|s| to_js(&search::study_topic_words(&s.all(), &category, by_level, limit as usize, offset as usize).map_err(js_err)?))
        }

        /// Study lists: a page of an Idioms & proverbs list (`sokdam100`, `sokdam_all`, `seongeo100`, `seongeo300`, `seongeo_learner`).
        #[wasm_bindgen(js_name = studyIdioms)]
        pub async fn study_idioms(&self, list: String, limit: u32, offset: u32) -> Result<JsValue, JsError> {
            self.with_store(|s| to_js(&search::study_idioms(&s.all(), &list, limit as usize, offset as usize).map_err(js_err)?))
        }

        /// Writing & usage lists: every 쓰기 expression, in list order (empty for a pack without the table).
        #[wasm_bindgen(js_name = writingExpressions)]
        pub async fn writing_expressions(&self) -> Result<JsValue, JsError> {
            self.with_store(|s| to_js(&search::writing_expressions(&s.all()).map_err(js_err)?))
        }

        /// Writing & usage lists: every confusable-word group, in list order.
        pub async fn confusables(&self) -> Result<JsValue, JsError> {
            self.with_store(|s| to_js(&search::confusables(&s.all()).map_err(js_err)?))
        }

        /// Version of the bundled SQLite (diagnostics).
        #[wasm_bindgen(js_name = sqliteVersion)]
        pub async fn sqlite_version(&self) -> Result<String, JsError> {
            let c = crate::sql::Conn::open_memory().map_err(js_err)?;
            let rows = c
                .query("SELECT sqlite_version(), (SELECT group_concat(compile_options) FROM pragma_compile_options WHERE compile_options LIKE 'ENABLE_FTS%')", &[])
                .map_err(js_err)?;
            Ok(format!("{} [{}]", rows[0].string(0), rows[0].string(1)))
        }

        /// Deconjugation candidates for a word (diagnostics / UI hints): `{lemma, rule}[]`.
        pub async fn deconjugate(&self, word: String) -> Result<JsValue, JsError> {
            to_js(&crate::deconjugate::deconjugate(&word))
        }
    }

    impl Default for Engine {
        fn default() -> Self {
            Engine::new()
        }
    }
}

#[cfg(target_arch = "wasm32")]
pub use wasm_api::Engine;
