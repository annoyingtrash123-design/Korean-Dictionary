// Engine adapter backed by the Rust/WASM core (core/ -> src/core-wasm, built with `npm run build:core`).
// To switch: in engine.ts replace the body with `export { createEngine } from './engine.wasm';`
// (worker.ts keeps calling createEngine()).
import init, { Engine as WasmEngine } from '../core-wasm/kdict_core.js';
import wasmUrl from '../core-wasm/kdict_core_bg.wasm?url';
import type { Engine } from './types';

export function createEngine(): Engine {
  let eng: WasmEngine | undefined;
  const e = () => {
    if (!eng) throw new Error('engine not initialised');
    return eng;
  };
  return {
    async init() {
      if (eng) return;
      await init({ module_or_path: wasmUrl });
      const w = new WasmEngine();
      await w.init();
      eng = w;
    },
    installedPacks: () => e().installedPacks(),
    beginImport: (id, total) => e().beginImport(id, total),
    writeChunk: (id, bytes) => e().writeChunk(id, bytes),
    // the generated typings may predate the 3-arg signature; extra args are harmless on an older wasm build
    finishImport: (id, version, sha256) => (e() as unknown as { finishImport(a: string, b: string, c?: string | null): Promise<void> }).finishImport(id, version, sha256 ?? null),
    deletePack: (id) => e().deletePack(id),
    search: (q, opts) => e().search(q, opts),
    entriesByHeadword: (hw, packs) => e().entriesByHeadword(hw, packs),
    entry: (source, id) => e().entry(source, id),
    hanjaChar: (ch) => e().hanjaChar(ch),
    wordsWithHanja: (ch, limit, offset) => e().wordsWithHanja(ch, limit, offset),
    similarWords: (source, id, limit) => e().similarWords(source, id, limit),
    sentences: (text, limit) => e().sentences(text, limit),
    // a wasm build from before the tags has no sentenceMeanings: no tags then
    sentenceMeanings: (hw) => ((e() as unknown as { sentenceMeanings?: (h: string) => Promise<{ ko: string; meaning: string }[]> }).sentenceMeanings?.(hw) ?? Promise.resolve([])),
    grammarList: () => e().grammarList(),
    grammarLessons: (source, id) => e().grammarLessons(source, id),
    seongeoZh: (hanja) => e().seongeoZh(hanja),
    writingExpressions: () => e().writingExpressions(),
    confusables: () => e().confusables(),
    gameWords: (level, limit) => e().gameWords(level, limit),
    gameWordsFor: (hws) => e().gameWordsFor(hws),
    chainCandidates: (starts, used, limit) => e().chainCandidates(starts, used, limit),
    chainCheck: (word) => e().chainCheck(word),
    home: (day) => e().home(day),
    studyOverview: () => e().studyOverview(),
    studyWords: (level, limit, offset) => e().studyWords(level, limit, offset),
    studyGrammar: (level) => e().studyGrammar(level),
    studyIdioms: (list, limit, offset) => e().studyIdioms(list, limit, offset),
    studyTopicWords: (category, byLevel, limit, offset) => e().studyTopicWords(category, byLevel, limit, offset),
    wordOfDay: (date) => e().wordOfDay(date),
    lookupInText: (text, offset, opts) => e().lookupInText(text, offset, opts),
    listTexts: () => e().listTexts(),
    getText: (id) => e().getText(id),
    warm: (step, packs) => e().warm(step, packs),
    diagnostics: async () => e().diagnostics(),
  };
}
