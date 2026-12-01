"""Random audit of the in-house screen: N rows the Sonnet screen did NOT list (counted as verified correct), drawn at
random from the finished C batches, written as one paste for outside models (prompt_c.txt on top). The sample ids are
saved next to this script (audit_R01.tsv), so the outside verdicts measure the screen's miss rate on "correct" rows.
python3 -I pipeline/qa/screening/random_audit.py OUT_DIR TAG N SEED C04 C05 ..."""
import sys, os, re, random
D = os.path.dirname(os.path.abspath(__file__)); ROOT = os.path.abspath(os.path.join(D, '..', '..', '..'))
out, tag, n, seed, tags = sys.argv[1], sys.argv[2], int(sys.argv[3]), int(sys.argv[4]), sys.argv[5:]
listed = set()
# rows already drawn for another audit are never drawn again, so the audits do not overlap
for f in os.listdir(D):
    if f.startswith('audit_') and f.endswith('.tsv') and f != f'audit_{tag}.tsv':
        listed.update(l.strip() for l in open(os.path.join(D, f), encoding='utf-8') if re.match(r'C\d\d-\d{4}$', l.strip()))
for t in tags:
    for l in open(os.path.join(D, 'results', f'{t}_sonnet.txt'), encoding='utf-8'):
        m = re.match(r'(C\d\d-\d{4}) \|', l)
        if m: listed.add(m.group(1))
rows = {}
for l in open(os.path.join(ROOT, 'pipeline/data/example_en.tsv'), encoding='utf-8'):
    if l.strip() and not l.startswith('#'):
        f = l.rstrip('\n').split('\t'); rows[tuple(f[:3])] = f
pool = []
for l in open(os.path.join(D, 'batches_c1000.idmap.tsv'), encoding='utf-8'):
    if l.startswith('#'): continue
    rid, e, s, x, w, m, kd = l.rstrip('\n').split('\t')
    if rid[:3] in tags and rid not in listed and (e, s, x) in rows:
        pool.append((rid, (e, s, x), w, m, kd))
sample = sorted(random.Random(seed).sample(pool, n), key=lambda r: r[0])
clean = lambda t: t.replace('\t', ' ').replace('\n', ' ').replace(' | ', ' / ').strip()
tmpl = open(os.path.join(D, 'prompt_c.txt'), encoding='utf-8').read()
head = tmpl.replace('BATCH {TAG} of C{N}', f'BATCH {tag}').replace('{TAG}', tag).replace('{COUNT}', str(n)).replace('{FIRST}', sample[0][0]).replace('{LAST}', sample[-1][0])
data = '\n'.join(' | '.join([rid, clean(w), clean(m), clean(kd), clean(rows[k][3]), clean(rows[k][4])]) for rid, k, w, m, kd in sample)
os.makedirs(out, exist_ok=True)
open(os.path.join(out, f'Audit_{tag}.txt'), 'w', encoding='utf-8').write(head + f'=== DATA {tag} ===\n{data}\n=== END OF DATA {tag} ===\n')
open(os.path.join(D, f'audit_{tag}.tsv'), 'w', encoding='utf-8').write(f'# {tag}: {n} random rows the Sonnet screen passed (seed {seed}, from {tags[0]}-{tags[-1]}; pool {len(pool)})\n' + '\n'.join(r[0] for r in sample) + '\n')
print(f'pool {len(pool)} unlisted rows; sample {n} written as Audit_{tag}.txt')
