# Example-English screening (AI translations of krdict examples)

All 47,353 AI translations in `pipeline/data/example_en.tsv` are being re-checked for meaning
errors by outside models (Gemini, Grok, ChatGPT), then each flagged row is judged and fixed here.

- `prompt_template.txt`: the instructions at the top of every batch.
- `batches_2000.idmap.tsv`: batch row id (B01-0001 …) → sentence key, headword and meaning. B01–B18 are
  고급 words, most common first; B19–B23 are 초급/중급. Sentences already screened in the trial
  batches are not included.
- `make_batches.py OUT_DIR [B04 …]`: rebuilds the one-paste batch files from the current English.
- `results/`: model replies (`Bxx_<model>.txt`) and the decisions applied (`Bxx_decided.json`).

Progress is the list of `results/Bxx_decided.json` files.

## idmap guard (C batches)
`batches_c1000.idmap.tsv` once carried an idiom's 뜻 (idioms/proverbs share the parent word's ext_id) and the
word's merged all-senses gloss instead of this sense's. C01–C03 went out like that; the judge input is rebuilt
from the corrected idmap. After any rebuild of the idmap run
`python3 -I pipeline/qa/screening/check_idmap.py <unpacked core.sqlite>` — it must report 0 bad rows.

## C04–C42: in-house screen (owner, 2026-11-28) — PAUSED, resume here
Process per batch: `PROMPT=prompt_c_sonnet.txt python3 -I make_batches_c.py OUT Cxx` → Sonnet screen (reads GUIDE.md;
lines MAJOR / MINOR / GLOSS / UNSURE; unlisted rows count as verified) → `judge_input.py` → Opus judge →
`results/Cxx_Cyy_decided.json` → `apply_decided.py`. Judge "unsure" decisions become UNSURE lines in the reply file.
UNSURE rows go to the owner in lists of 1,000 for outside models: `collect_unsure.py results/ OUT` (ledger
`outside_queue.tsv`; `--final` writes the last partial list).
Progress: C04–C22 judged and applied; C23–C24 screened (not judged); C25 interrupted by the weekly limit (rerun it). Outside lists of 500: O01 back from five outside runs (results/O01_*.txt: 204 rows flagged by any model) — to be judged.
Data problems found by the judge, not yet fixed: C10-0004 (부자유스럽다: the example uses 부자연스러운, a different word);
glosses 비합리성 ("illogcality"), 백지화되다 and 밥상보 (garbled definitions). Name spellings vary across example_en.tsv
(Seung-gyu / Seunggyu / Seungkyu, Minjun / Min-jun …): a possible clean-up.
