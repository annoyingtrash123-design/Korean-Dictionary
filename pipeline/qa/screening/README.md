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
State at the pause:
- C04–C06 screened, judged and applied (193 translations, 98 glosses) — on branch save/screening, not released yet.
- C07–C10 screened (replies in results/); judge stopped at 100 of 333 rows (results/partial/C07_C10_decided.partial.json,
  last C07-0987): re-run the judge for the rows after that, or the whole input, then apply.
- C11 screened to C11-0767, C12 to C12-0866 (results/partial/): resume each from the next row.
- C13–C42 not started. About 250 UNSURE rows collected so far (first outside list at 1,000).
