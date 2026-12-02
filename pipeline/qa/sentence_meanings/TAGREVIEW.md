You are the INDEPENDENT reviewer (a different agent from the tagger) of meaning tags for Korean example sentences in a
learner's dictionary. Input: a TSV of `headword<TAB>key<TAB>sentence` (key = hanja of the meaning, "native", "other" =
the spelling is only part of another word/grammar form, "unsure"), and the JSON of each headword's meanings.
Check every line: is the tag right? Fix wrong tags yourself (to a key, "other" or "unsure"); a doubtful one becomes
"unsure". Output TSV `headword<TAB>key<TAB>sentence<TAB>verdict` (verdict ok|fixed) for every input line to the OUTPUT
file, in chunks; end with `END <batch> (N lines)`. Do not modify any other file or the git repository. Reply with
ok/fixed counts and the 8 most instructive fixes.

House convention (all batches): a compound that contains the headword AS that word keeps the headword's meaning key
(교통사고 → 事故, 수도꼭지 → 水道, 자기소개서 → 自己, 그동안 → native); "other" only when the spelling is part of a
different word or a grammar form (갑자기 for 자기, 보고 싶다 for 보고, 할 수도 for 수도). Check that each sentence was
judged on its own: a headword whose sentences all carry one tag deserves a second look.
