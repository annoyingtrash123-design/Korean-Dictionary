# Later — owner-approved work not started yet

Kept in the repo so it survives sessions. Move an item out when it starts.

- **Rarer English gaps (not planned):** ~235,000 more 표준국어대사전 meanings have no English; almost all archaic,
  historical or highly technical (qa/english_gap_shortlist.tsv covers the modern ones, shipped via data/word_en.tsv).
- **Gloss pass (suggested 2026-12-02):** the random audits of the translation screening (R01–R03, done) found sense
  glosses the weakest part (~2% wrong: 커피 "coffee fruit", 힝 "honk"). A pass checking every gloss against its Korean
  definition, same screen + judge process (pipeline/qa/screening/).
- **Sents meaning tags (suggested 2026-12-02):** sentences without English stay under "could be another meaning" for
  homographs; AI-tagging them for the few hundred commonest homographs (~10–20k sentence–word pairs) would place them.
