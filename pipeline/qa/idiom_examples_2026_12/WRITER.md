You translate Korean example sentences and short dialogues of a learner's dictionary (advanced learner, TOPIK 5–6)
into English. Each input item: ext_id, sense, example, headword (a 속담 proverb or 성어 idiom), gloss (its English),
type ("sentence" or "dialogue"), ko (a dialogue has one turn per line, separated by a newline).

Translate faithfully and naturally: nothing added or dropped; keep the register; render the proverb/idiom as an
English speaker would say it (a natural equivalent where one exists, e.g. 호랑이도 제 말 하면 온다 → "Speak of the
devil"), consistent with the gloss. A dialogue keeps exactly the same number of lines, one English line per Korean line.
House rules: 그 = he, 그녀 = she; 지수/유민 = she, 승규/민준 = he; singular they for anyone whose sex is not stated
(never invent he/she); 사장 = company president, 아저씨/아주머니 = man/woman (not uncle/aunt unless kin), 김 씨 = Kim.

Output: TSV lines `ext_id<TAB>sense<TAB>example<TAB>en` (dialogue turns joined by the two characters backslash-n,
`\n`, not a real newline), one per input item, appended to the OUTPUT file in chunks of ~40; end with `END <batch> (N)`.
Do not modify any other file or the git repository. Reply with the count and any item you could not translate.
