import type { Entry, Sentence } from './types';

/** The Sents tab searches the sentence corpus by spelling, which cannot tell homographs apart (선물 膳物 "present" vs
 *  先物 "futures"). When a spelling has several meanings, each sentence is given to the meaning(s) whose English glosses
 *  its translation uses; a sentence that matches none (or has no translation) is shown only under the most common
 *  meaning. With a single meaning every sentence is shown, as before. */

const STOP = new Set(['a', 'an', 'the', 'to', 'be', 'of', 'in', 'on', 'for', 'and', 'or', 'with', 'by', 'as', 'at', 'from',
  "one's", 'ones', 'one', 'someone', "someone's", 'something', 'thing', 'things', 'it', 'its', 'is', 'are', 'that', 'this',
  'kind', 'sort', 'type', 'way', 'state', 'act', 'being', 'make', 'do', 'get', 'have', 'person', 'people', 'not', 'very']);

/** A crude English stem: lower-case, without a plural/verb ending, cut to six letters so that word families meet
 *  (gifts → gift, futures/future → futur, apology/apologize → apolog). */
export function stem(w: string): string {
  let s = w.toLowerCase().replace(/[’']s$/, '');
  for (const suf of ['ies', 'es', 's', 'ed', 'ing', 'e']) {
    if (s.length > suf.length + 3 && s.endsWith(suf)) { s = s.slice(0, -suf.length); break; }
  }
  return s.slice(0, 6);
}

const words = (t: string) => t.toLowerCase().split(/[^a-z’']+/).filter(Boolean);

/** Content-word stems of an entry's English (the summary gloss and every sense's gloss). */
export function glossStems(e: Entry): Set<string> {
  const texts = [e.gloss ?? '', ...(e.data?.senses ?? []).map((s) => s.gloss ?? '')];
  const out = new Set<string>();
  for (const t of texts) {
    for (const w of words(t.replace(/\([^)]*\)/g, ' '))) {
      if (w.length >= 3 && !STOP.has(w)) out.add(stem(w));
    }
  }
  return out;
}

/** Homographs grouped by meaning: one group per hanja spelling, one for native words (no hanja); entries of several
 *  dictionaries for the same word fall into the same group. */
export function meaningKey(e: Entry): string {
  // hanja characters only: "沙果/砂果" (krdict) and "沙果砂果" (stdict) are the same word
  return (e.hanja ?? '').replace(/[^\u3400-\u9fff\uf900-\ufaff]/g, '');
}

/** shown: sentences that fit this meaning (for the most common meaning also those we cannot tell); unsure: for a
 *  less common meaning, sentences whose English (or lack of it) does not say which meaning they use; hidden: how many
 *  fit another meaning instead. */
export interface SenseSentences { shown: Sentence[]; unsure: Sentence[]; hidden: number; filtered: boolean }

/** `tags`: reviewed meaning tags of this spelling's sentences (sentence → hanja of the meaning, "native", or "other" =
 *  the spelling is only part of another word there). A tag decides; English matching places the untagged rest. */
export function sentencesForMeaning(sents: Sentence[], me: Entry, homographs: Entry[], tags: Map<string, string> = new Map()): SenseSentences {
  const groups = new Map<string, { stems: Set<string>; rank: number }>();
  for (const e of [me, ...homographs]) {
    if (e.headword !== me.headword) continue;
    const k = meaningKey(e);
    const g = groups.get(k) ?? { stems: new Set<string>(), rank: Infinity };
    for (const s of glossStems(e)) g.stems.add(s);
    g.rank = Math.min(g.rank, e.rank ?? Infinity);
    groups.set(k, g);
  }
  const mine = meaningKey(me);
  const mineTag = meaningKey(me) || 'native';
  // "other": the spelling is only part of another word in that sentence; it belongs to no meaning of this headword
  sents = sents.filter((s) => tags.get(s.ko) !== 'other');
  if (groups.size < 2) return { shown: sents, unsure: [], hidden: 0, filtered: false };
  // a sentence belongs to every meaning whose English it uses (a stem two meanings share, e.g. a hanja-less Wiktionary
  // 선물 that also lists "futures", counts for both: dropping shared stems hid 先物's own futures sentence)
  const owned = new Map([...groups.entries()].map(([k, g]) => [k, g.stems] as const));
  const main = [...groups.entries()].sort((a, b) => a[1].rank - b[1].rank)[0][0];
  const shown: Sentence[] = [], unsure: Sentence[] = [];
  let hidden = 0;
  for (const s of sents) {
    const tag = tags.get(s.ko);
    if (tag) { if (tag === mineTag) shown.push(s); else hidden++; continue; }
    const ws = new Set(words(s.en ?? '').map(stem));
    const hits = [...owned.entries()].filter(([, st]) => [...st].some((x) => ws.has(x))).map(([k]) => k);
    if (hits.includes(mine)) shown.push(s);
    else if (hits.length) hidden++;
    // English that names none of the meanings: the spelling may be part of another word ("받을 수도 있어" under 수도);
    // fold it for every meaning. Untranslated, untagged sentences go to the commonest meaning as before.
    else if (mine === main && !s.en) shown.push(s);
    else unsure.push(s);
  }
  return { shown, unsure, hidden, filtered: true };
}
