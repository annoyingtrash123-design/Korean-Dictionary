export type Source = 'krdict' | 'hanppuri' | 'wikt' | 'kengdic' | 'stdict' | 'opendict' | 'cedict' | 'zhwikt';
export const SOURCE_ORDER: Source[] = ['krdict', 'hanppuri', 'wikt', 'kengdic', 'stdict', 'opendict', 'cedict', 'zhwikt'];
export const SOURCE_TITLE: Record<Source, string> = {
  krdict: 'krdict 한국어기초사전',
  hanppuri: '한뿌리 grammar notes (AI-assisted)',
  wikt: 'Wiktionary',
  kengdic: 'kengdic',
  stdict: '표준국어대사전 (Korean)',
  opendict: '우리말샘 (Korean)',
  cedict: 'CC-CEDICT',
  zhwikt: 'Wiktionary (Chinese)',
};
/** Heading of an entry's source group. The hanppuri source holds AI-assisted overlays: grammar notes (kind 'grammar'),
 *  English for 표준국어대사전 meanings that had none (`data.en_overlay === 'word_en'`: words, not idioms), and the
 *  English of 속담/성어 that krdict lacks: say which one. */
export const entrySourceTitle = (e: { source: string; kind?: string; data?: { en_overlay?: string } }): string =>
  e.source !== 'hanppuri' || e.kind === 'grammar' ? (SOURCE_TITLE as Record<string, string>)[e.source] ?? e.source
    : e.data?.en_overlay === 'word_en' ? '한뿌리 English notes (AI-assisted)' : '한뿌리 idiom notes (AI-assisted)';
export const SOURCE_SHORT: Record<Source, string> = { krdict: 'krdict', hanppuri: '한뿌리', wikt: 'wikt', kengdic: 'kengdic', stdict: 'stdict', opendict: '우리말샘', cedict: 'CC-CEDICT', zhwikt: 'zh-wikt' };
/** Korean-only sources (lang 'ko'): never preferred over an English source. */
export const isKoSource = (s: string) => s === 'stdict' || s === 'opendict';

export interface Example {
  ko: string; en?: string; type?: 'phrase' | 'sentence' | 'dialogue';
  /** English is an AI translation (pipeline example_en) */ en_ai?: boolean;
  /** the Korean sentence itself was written by AI (grammar overlay, source hanppuri) */ ko_ai?: boolean;
}
export interface Rel { type: string; word: string }
export interface Sense {
  pos?: string; gloss?: string; roman?: string; def?: string; ko_def?: string; note?: string; pattern?: string;
  tags?: string[]; examples?: Example[]; rel?: Rel[];
  /** gloss is AI-written and reviewed: a correction of a dictionary's English (gloss_fixes), or the English of our own
   *  entry (idiom / word overlays, which carry `ko_def_source`) */
  gloss_ai?: boolean;
  /** the English `def` was written by AI (grammar overlay, source hanppuri) */
  def_ai?: boolean;
  /** the Korean definition was written by AI; else it is copied from `ko_def_source` */
  ko_def_ai?: boolean;
  /** where the Korean definition comes from: "stdict:<id>" | "opendict:<id>" | "ai" */
  ko_def_source?: string;
}
export interface EntryData {
  senses: Sense[]; related?: Rel[]; category?: string; etym?: string; origin_note?: string;
  /** Hanja filled in from 표준국어대사전 ('stdict'; never set for hanja the source dictionary itself gives) and the rule that matched. */
  hanja_src?: string; hanja_rule?: string;
  /** set on hanppuri overlay entries: which overlay ("word_en": English for a 표준국어대사전 meaning) */
  en_overlay?: string;
}
export interface EntryRow {
  id: number; source: Source; headword: string; hw_norm: string; homonym?: number;
  hanja?: string; pos?: string; pron?: string; lang: 'en' | 'ko';
  level?: number; rank: number; kind: 'word' | 'phrase' | 'idiom' | 'proverb' | 'grammar';
  gloss?: string;
}
export interface Entry extends EntryRow { data: EntryData }

export type MatchKind = 'exact' | 'form' | 'deconj' | 'prefix' | 'fts' | 'hanja';
export interface ResultRow {
  source: Source; id: number; headword: string; hanja?: string; pos?: string; level?: number;
  gloss?: string; kind: EntryRow['kind']; pack: string; via?: MatchKind;
  rank: number; homonym?: number; pron?: string; lang: 'en' | 'ko'; hw_norm: string;
}
export interface HanjaChar { ch: string; readings?: string; meaning_en?: string; strokes?: number; radical?: string; word_count?: number; hun?: string; eumhun?: string }
export interface GrammarRow { id: number; entry_id?: number; pattern: string; category: string; level?: number; summary_en?: string; sort?: number }
export interface Sentence { ko: string; en: string | null; source: string | null; id?: number }

/** Wiktionary translation-table data for English queries (`en_ko`, core pack, optional). */
export interface EnKoWord { ko: string; roman?: string | null }
export interface EnKoSense { term: string; pos: string; sense?: string | null; words: EnKoWord[] }
export interface EnKoPhrase { term: string; pos: string; sense?: string | null; words: EnKoWord[] }
/** A Korean word reached through an English synonym (`via`), from WordNet. */
export interface EnRelWord { ko: string; via: string }
export interface EnRelSense { pos: string; sense?: string | null; words: EnRelWord[] }

export type SearchMode = 'hangul' | 'latin' | 'han' | 'empty';   // UI-side script detection
export interface SearchResult {
  mode: 'hangul' | 'english' | 'hanja'; rows: ResultRow[]; hanja?: HanjaChar[];
  deconj?: { lemma: string; rule: string }[]; grammarHints?: string[];
  /** English queries: Korean translations of the query term, by part of speech and sense. */
  translations?: EnKoSense[];
  /** English queries: Korean words through WordNet synonyms, for parts of speech the Korean
   *  dictionaries never gloss the query with ("articulate" adj. → fluent → 유창하다). */
  related?: EnRelSense[];
  /** English queries: base form searched instead of the query ("took" → "take"). */
  enBase?: string;
  /** English queries: multi-word expressions starting with / containing the query. */
  phrases?: EnKoPhrase[];
}

// ---- Reader (see docs/READER.md "texts pack + engine API") ----
export interface TextLabels { notes?: 'ai' | null; translation?: string | null; modern?: 'ai' | 'wikisource' | null; text?: 'original' | 'ai' | null;
  /** "ai": paragraph breaks and chapter headings were added by an editor (the text itself is unchanged). */
  sections?: 'ai' | null }
/** AI-written learner essay attached to a primary source as context (`notes.background`). */
export interface TextBackground {
  id: string; title_ko?: string | null; title_en?: string | null; level?: string | null;
  paragraphs: { ko: string; en?: string | null }[];
  vocab?: { word: string; gloss_en: string; level?: number | null }[] | null;
  questions?: { q_ko: string; q_en?: string; answer_en?: string }[] | null;
  reviewed?: boolean;
}
export interface TextSummary {
  id: string; shelf: string; period?: string | null; year?: number | null; script: 'hangul' | 'hanmun' | 'mixed' | string;
  level?: string | null; chars: number; title_ko: string; title_en?: string | null; author_ko?: string | null; author_en?: string | null;
  date?: string | null; themes: string[]; /** not the complete work */ excerpt?: boolean; labels: TextLabels; summary_ko?: string; summary_en?: string;
}
export interface TextParagraph { n: number; orig: string; modern?: string | null; reading?: string | null; en?: string | null }
export interface TextProvenance { source?: string; url?: string; page_title?: string; revision_id?: string | number; revision_timestamp?: string; edition?: string; licence?: string; fetched_at?: string; english_source?: string }
export interface TextDoc {
  id: string;
  meta: { title_ko: string; title_en?: string; author_ko?: string; author_en?: string; author_dates?: string; date?: string; year?: number; period?: string; themes?: string[]; shelf?: string; script?: string; excerpt?: boolean; excerpt_note?: string; scope?: string; pd_basis?: string; [k: string]: unknown };
  card: { summary_ko?: string; summary_en?: string; level?: string; edition_ko?: string; edition_en?: string };
  notes: { ko?: string; en?: string; background?: TextBackground | null };
  provenance?: TextProvenance | null;
  labels: TextLabels;
  review?: { status?: string; [k: string]: unknown } | null;
  vocab?: { word: string; gloss_en: string; level?: number | null }[] | null;
  questions?: { q_ko: string; q_en?: string; answer_en?: string }[] | null;
  paragraphs: TextParagraph[];
}
/** `lookupInText` result: offsets are UTF-16 code units of the text passed in, `end` exclusive. */
export interface TextMatch { match: string; start: number; end: number; rows: ResultRow[]; hanja?: HanjaChar; deconj?: { lemma: string; rule: string }[] }

export interface Engine {
  init(): Promise<void>;
  installedPacks(): Promise<{ id: string; version: string; bytes: number }[]>;
  beginImport(packId: string, totalBytes: number): Promise<void>;
  writeChunk(packId: string, bytes: Uint8Array): Promise<void>;
  /** `sha256`: hex digest of the uncompressed DB; the engine verifies it (throws on mismatch, old pack stays intact). */
  finishImport(packId: string, version: string, sha256?: string | null): Promise<void>;
  deletePack(packId: string): Promise<void>;
  search(query: string, opts: { packs: string[]; limit?: number }): Promise<SearchResult>;
  entriesByHeadword(hw: string, packs: string[]): Promise<Entry[]>;
  entry(source: string, id: number): Promise<Entry | null>;
  hanjaChar(ch: string): Promise<HanjaChar | null>;
  wordsWithHanja(ch: string, limit: number, offset: number): Promise<ResultRow[]>;
  /** Other words whose first English gloss is one of this entry's first two gloss items. */
  similarWords(source: string, id: number, limit: number): Promise<ResultRow[]>;
  sentences(text: string, limit: number): Promise<{ ko: string; en: string | null; source: string | null }[]>;
  sentenceMeanings(headword: string): Promise<{ ko: string; meaning: string }[]>;
  grammarList(): Promise<GrammarRow[]>;
  grammarLessons(source: string, id: number): Promise<GrammarLessonRow[]>;
  seongeoZh(hanja: string): Promise<SeongeoZh | null>;
  writingExpressions(): Promise<WritingExpr[]>;
  confusables(): Promise<Confusable[]>;
  gameWords(level: number, limit: number): Promise<GameWord[]>;
  gameWordsFor(headwords: string[]): Promise<GameWord[]>;
  chainCandidates(starts: string[], used: string[], limit: number): Promise<GameWord[]>;
  chainCheck(word: string): Promise<GameWord | null>;
  home(day: number): Promise<HomeData>;
  studyOverview(): Promise<StudyOverview>;
  studyWords(level: number, limit: number, offset: number): Promise<StudyWord[]>;
  studyGrammar(level: number): Promise<StudyGrammar[]>;
  studyTopicWords(category: string, byLevel: boolean, limit: number, offset: number): Promise<StudyWord[]>;
  studyIdioms(list: string, limit: number, offset: number): Promise<StudyIdiom[]>;
  wordOfDay(date: string): Promise<ResultRow | null>;
  listTexts(): Promise<TextSummary[]>;
  getText(id: string): Promise<TextDoc | null>;
  lookupInText(text: string, offset: number, opts: { packs: string[]; limit?: number }): Promise<TextMatch>;
  /** Background warm-up step over `packs`; resolves to whether more steps remain. */
  warm(step: number, packs: string[]): Promise<boolean>;
  /** Engine diagnostics log (startup file discovery, pack swaps). */
  diagnostics(): Promise<string>;
}

export interface PackInfo { id: string; installed: boolean; version?: string; bytes?: number; installedAt?: number }
export interface PackStatus { ready: boolean; packs: Record<string, PackInfo>; error?: string }

export interface ManifestChunk { file: string; bytes?: number }
export interface ManifestPack {
  /** Content fingerprint: changes only when the pack's data changes (older manifests: absent, use the manifest version). */
  version?: string;
  id: string; required: boolean; file: string; bytes: number; gz_bytes: number; sha256?: string;
  chunks: (string | { file?: string; name?: string; url?: string; bytes?: number; gz_bytes?: number })[];
  counts?: Record<string, number>;
}
export interface Manifest { version: string; packs: ManifestPack[] }

export interface Progress { pack: string; phase: 'download' | 'install' | 'done'; done: number; total: number; chunk?: number; chunks?: number }

/** Home page content (`home`): see core/src/search/home.rs. `words` / `grammar` are empty in packs without the `curriculum` table. */
export interface HomeExample { ko: string; en: string | null; en_ai: boolean }
export interface HomeRel { type: string; word: string }
export interface HomeWord { source: Source; id: number; headword: string; homonym: number | null; hanja: string | null; pos: string | null; level: number; gloss: string; ko_def: string | null; related: HomeRel[]; examples: HomeExample[] }
export interface HomeGrammar { id: number; pattern: string; level: number; summary_en: string | null; ko_def: string | null; related: HomeRel[]; entry: { source: Source; id: number; homonym: number | null; pos: string | null } | null; examples: HomeExample[] }
/** kind: 'proverb' (속담) and 'seongeo' (성어) come from the study lists; 'idiom' only from old packs. */
export interface HomeIdiom { source: Source; id: number; headword: string; homonym: number | null; hanja?: string | null; pos: string | null; kind: 'idiom' | 'proverb' | 'seongeo'; gloss: string; ko_def: string | null; related: HomeRel[]; examples: HomeExample[] }
export interface HomeData { words: HomeWord[]; grammar: HomeGrammar[]; idioms: HomeIdiom[] }

/** Built-in study lists (Lists tab): see core/src/search/study.rs. Empty arrays when the pack lacks `curriculum` / `topic`. */
export interface StudyOverview { vocab: { level: number; count: number }[]; grammar: { level: number; count: number }[]; topics: { category: string; count: number }[]; idioms?: StudyIdiomList[]; usage?: UsageCounts }
/** Idioms & proverbs lists (`study_item`): absent on packs that predate them. */
export interface StudyIdiomList { list: string; count: number }
export interface StudyIdiom { rank: number; kind: 'sokdam' | 'seongeo'; title: string; headword: string; gloss: string; pack: string; hanja?: string | null; entry: { source: Source; id: number; homonym: number | null; pos: string | null } | null }
export interface StudyWord { source: Source; id: number; headword: string; homonym: number | null; hanja: string | null; pos: string | null; level: number | null; gloss: string }
export interface StudyGrammar { form: string; pattern: string; summary_en: string | null; entry: { source: Source; id: number; homonym: number | null; pos: string | null } | null; has_lesson: boolean }

/** A reviewed grammar mini-lesson as the engine returns it (`body` is JSON text: see `lib/lesson.ts`). */
export interface GrammarLessonRow { level: number; form: string; body: string }

/** "Chinese & English" block of a 성어 (core pack `seongeo_zh`): the CC-CEDICT chengyu (exact hanja match) and, once
 *  reviewed, an English idiom with the same meaning (AI-written: `en_ai`). */
export interface SeongeoZh {
  hanja: string;
  zh_trad: string | null; zh_simp: string | null; zh_pinyin: string | null; zh_en: string[];
  en_equiv: string | null; en_note: string | null; en_ai: boolean;
}

/** Rows of the "Writing & usage" study lists (core pack `writing_expr` / `confusable`; 0: not in the pack). */
export interface UsageCounts { writing: number; confusables: number }
/** A dictionary or grammar entry a row links to (null/absent: the app searches for the word instead). */
export interface UsageEntryRef { source: string; id: number; homonym: number | null; pos: string | null }
/** A 쓰기 expression for TOPIK writing 51-54 (AI-written, reviewed: `ai`). `register`: why it is written style and which spoken forms to avoid. */
export interface WritingExpr {
  id: string; group: string; expr: string; meaning: string; register: string;
  examples: { ko: string; en: string }[];
  entry: UsageEntryRef | null; ai: boolean;
}
/** One word of a confusable group; `wrong`: a spelling people write that is not valid (no sentence, no entry). */
export interface ConfusableWord { word: string; wrong: boolean; ko: string; en: string; entry: UsageEntryRef | null }
/** A group of near-synonyms or look-alikes (`kind`: spelling, meaning or grammar), AI-written and reviewed. */
export interface Confusable { id: string; kind: 'spelling' | 'meaning' | 'grammar'; words: ConfusableWord[]; explanation: string; mistake: string; ai: boolean }

/** A quiz word (Games tab). `examples`: Korean example sentences for Fill the gap. */
export interface GameWord { source: string; id: number; headword: string; hanja?: string | null; pos?: string | null; level?: number | null; gloss: string; examples: string[] }
