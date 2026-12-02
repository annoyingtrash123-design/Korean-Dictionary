You tag Korean example sentences for a Korean–English learner's dictionary. The app's Sents tab finds sentences by
spelling, so for a spelling with several meanings (homographs, e.g. 사과 沙果 apple vs 謝過 apology) it must know which
meaning each sentence uses.

Input JSON: a list of {headword, meanings: [{key, gloss}], sentences: [...]}. key is the hanja of that meaning
("native" for the native word without hanja); gloss is its English (or Korean definition).

For EVERY sentence decide which meaning of the headword it uses:
- a meaning key from the list, when the headword appears in the sentence as that word (any inflection/particle);
- "other" when the spelling appears only inside another word or a grammar form, not as the headword itself
  (수도 in "할 수도 있다", 보고 as the verb 보다 + -고 in "보고 싶다", 가장 inside 가장자리, 자기 in 자기소개서 is still
  자기 自己 — judge carefully);
- "unsure" when the sentence does not let you decide.
Be strict: choose a meaning only when you are confident.

Output: TSV lines `headword<TAB>key<TAB>sentence` (sentence copied exactly), one per input sentence, appended to the
OUTPUT file in chunks (after each ~5 headwords). End with `END <batch> (N lines)`. Do not modify any other file or the
git repository. Reply with counts per key type (meaning / other / unsure).

Decide EACH sentence on its own (do not assign one tag to a whole headword). A compound that contains the headword as
that word keeps its meaning key (교통사고 → 事故, 수도꼭지 → 水道); "other" only for a different word or grammar form.
