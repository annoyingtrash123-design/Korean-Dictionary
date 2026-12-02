import { describe, expect, it } from 'vitest';
import { sentencesForMeaning, stem } from './sentence-sense';
import type { Entry, Sentence } from './types';

const entry = (id: number, hanja: string | undefined, gloss: string, rank: number): Entry => ({
  id, source: 'krdict', headword: '선물', hw_norm: '선물', hanja, lang: 'ko', rank, kind: 'word', gloss, data: { senses: [{ gloss }] },
} as Entry);

const gift = entry(1, '膳物', 'present; gift', 100);
const futures = entry(2, '先物', 'futures', 9000);
const S = (ko: string, en: string | null): Sentence => ({ ko, en, source: 'tatoeba' });
const sents = [
  S('선물을 주다', 'to give a present'),
  S('크리스마스 선물을 사야 해.', 'I need to buy Christmas gifts.'),
  S('선물 거래가 늘었다.', 'Futures trading increased.'),
  S('선물이에요.', 'Here you go.'),           // matches no meaning: only under the most common one
  S('선물', null),
];

describe('sentencesForMeaning', () => {
  it('stems plural and verb endings', () => {
    expect(stem('gifts')).toBe(stem('gift'));
    expect(stem('futures')).toBe(stem('future'));
    expect(stem('presented')).toBe(stem('present'));
    expect(stem('apologize')).toBe(stem('apology'));
  });
  it('gives each sentence to the homograph whose English it uses (선물 先物 futures vs 膳物 present)', () => {
    const f = sentencesForMeaning(sents, futures, [gift, futures]);
    expect(f.shown.map((s) => s.en)).toEqual(['Futures trading increased.']);
    expect(f.hidden).toBe(2);                                    // present, gifts: the other 선물
    expect(f.unsure.map((s) => s.ko)).toEqual(['선물이에요.', '선물']);   // cannot tell: offered folded, not hidden
    expect(f.filtered).toBe(true);
    const g = sentencesForMeaning(sents, gift, [gift, futures]);
    expect(g.shown.map((s) => s.ko)).toEqual(['선물을 주다', '크리스마스 선물을 사야 해.', '선물']);
    expect(g.unsure.map((s) => s.ko)).toEqual(['선물이에요.']);   // English naming no meaning: folded, even for the commonest
  });
  it('keeps a sentence for its meaning when another (hanja-less Wiktionary) entry shares the word (CI: 선물 futures)', () => {
    const wikt = { ...gift, id: 5, source: 'wikt', hanja: undefined, gloss: 'gift; present; futures', data: { senses: [{ gloss: 'gift; present; futures' }] } } as Entry;
    const own = S('투자자들이 원유 선물을 대량으로 사들였다.', 'Investors bought large amounts of crude oil futures.');
    const f = sentencesForMeaning([...sents, own], futures, [gift, futures, wikt]);
    expect(f.shown.map((s) => s.ko)).toContain(own.ko);
    expect(f.shown.some((s) => /gift|present/i.test(s.en ?? ''))).toBe(false);
  });
  it('a reviewed tag decides: it places untranslated sentences and drops "other" (spelling inside another word)', () => {
    const apple = { ...gift, id: 11, headword: '사과', hanja: '沙果砂果', gloss: 'apple', data: { senses: [{ gloss: 'apple' }] } } as Entry;
    const sorry = { ...gift, id: 12, headword: '사과', hanja: '謝過', gloss: 'apology', rank: 200, data: { senses: [{ gloss: 'apology' }] } } as Entry;
    const ss = [S('늦어서 사과를 드렸다.', null), S('사과를 깎았다.', null), S('사과나무 아래.', null), S('불사과?', null)];
    const tags = new Map([['늦어서 사과를 드렸다.', '謝過'], ['사과를 깎았다.', '沙果砂果'], ['불사과?', 'other']]);
    const r = sentencesForMeaning(ss, sorry, [apple, sorry], tags);
    expect(r.shown.map((s) => s.ko)).toEqual(['늦어서 사과를 드렸다.']);
    expect(r.unsure.map((s) => s.ko)).toEqual(['사과나무 아래.']);   // untagged and no English: still folded
    const a = sentencesForMeaning(ss, apple, [apple, sorry], tags);
    expect(a.shown.map((s) => s.ko)).toEqual(['사과를 깎았다.', '사과나무 아래.']);
    expect(a.shown.some((s) => s.ko === '불사과?')).toBe(false);
  });
  it('shows everything when the spelling has one meaning (several dictionaries, same hanja)', () => {
    const r = sentencesForMeaning(sents, gift, [gift, { ...gift, id: 9, source: 'kengdic' } as Entry]);
    expect(r).toEqual({ shown: sents, unsure: [], hidden: 0, filtered: false });
  });
  it('treats the same hanja written differently as one meaning (沙果/砂果 = 沙果砂果)', () => {
    const a = { ...gift, hanja: '沙果/砂果' } as Entry, b = { ...gift, id: 7, source: 'stdict', hanja: '沙果砂果', gloss: '사과나무의 열매.' } as Entry;
    expect(sentencesForMeaning(sents, a, [a, b]).filtered).toBe(false);
  });
});
