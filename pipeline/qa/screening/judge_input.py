"""Judge input from in-house screen replies: every MAJOR / MINOR / GLOSS line with the row's data.
python3 -I pipeline/qa/screening/judge_input.py REPLIES_DIR OUT.json C07 C08 ..."""
import sys, os, re, json
D = os.path.dirname(os.path.abspath(__file__)); ROOT = os.path.abspath(os.path.join(D, '..', '..', '..'))
replies, out, tags = sys.argv[1], sys.argv[2], sys.argv[3:]
rows = {}
for l in open(os.path.join(ROOT, 'pipeline/data/example_en.tsv'), encoding='utf-8'):
    if l.strip() and not l.startswith('#'):
        f = l.rstrip('\n').split('\t'); rows[tuple(f[:3])] = f
idmap = {}
for l in open(os.path.join(D, 'batches_c1000.idmap.tsv'), encoding='utf-8'):
    if not l.startswith('#'):
        rid, e, s, x, w, m, kd = l.rstrip('\n').split('\t'); idmap[rid] = (e, s, x, w, m, kd)
items = {}
for t in tags:
    for l in open(os.path.join(replies, f'{t}_sonnet.txt'), encoding='utf-8'):
        f = [x.strip() for x in l.split('|')]
        if len(f) >= 3 and f[1] in ('MAJOR', 'MINOR', 'GLOSS') and re.match(r'C\d\d-\d{4}$', f[0]):
            e, s, x, w, m, kd = idmap[f[0]]; r = rows[(e, s, x)]
            it = items.setdefault(f[0], dict(id=f[0], ext_id=e, sense=s, ex=x, word=w, gloss=m, ko_def=kd, ko=r[3], en=r[4], flags=[]))
            it['flags'].append(dict(kind=f[1], reason=f[2], proposal=f[3] if len(f) > 3 else ''))
json.dump(sorted(items.values(), key=lambda i: i['id']), open(out, 'w', encoding='utf-8'), ensure_ascii=False, indent=0)
print(len(items), 'rows')
