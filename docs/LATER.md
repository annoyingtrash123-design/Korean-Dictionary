# Later — owner-approved work not started yet

Kept in the repo so it survives sessions. Move an item out when it starts.

- **Translation screening C04–C42 (paused 2026-11-28, mid-way):** in-house Sonnet screen + Opus judge; UNSURE rows go
  to the owner in lists of 1,000 for outside models. Where it stopped and how to resume: pipeline/qa/screening/README.md.
- **Search benchmark:** once the packs carry the word_en overlay, drop the `known` mark of `futures → 선물`
  (core/tests/golden_queries.tsv); the benchmark prints it under "now passing".
- **Rarer English gaps (not planned):** ~235,000 more 표준국어대사전 meanings have no English; almost all archaic,
  historical or highly technical (qa/english_gap_shortlist.tsv covers the modern ones, shipped via data/word_en.tsv).
