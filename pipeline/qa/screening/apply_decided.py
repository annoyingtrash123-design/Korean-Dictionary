"""Apply a judge's decisions to the reviewed overlays.
python3 -I pipeline/qa/screening/apply_decided.py results/Cxx_decided.json [...]

Each decision: {id, ext_id, sense, ex, ko, translation: keep|fix, en_new?, gloss: keep|fix|null, gloss_new?, note}.
translation=fix rewrites the English of that example in pipeline/data/example_en.tsv (only when the row's Korean still
matches `ko`); gloss=fix appends a row to pipeline/data/gloss_fixes.tsv (ext_id, sense, ko_def, old gloss, new gloss),
taking ko_def and the old gloss from batches_c1000.idmap.tsv, unless that sense already has a fix."""
import sys, os, json
D = os.path.dirname(os.path.abspath(__file__)); ROOT = os.path.abspath(os.path.join(D, '..', '..', '..'))
EX = os.path.join(ROOT, 'pipeline/data/example_en.tsv')
GF = os.path.join(ROOT, 'pipeline/data/gloss_fixes.tsv')


def main(paths):
    decisions = [d for p in paths for d in json.load(open(p, encoding='utf-8'))]
    idmap = {}
    for l in open(os.path.join(D, 'batches_c1000.idmap.tsv'), encoding='utf-8'):
        if not l.startswith('#'):
            rid, e, s, x, w, m, kd = l.rstrip('\n').split('\t'); idmap[rid] = (m, kd)
    lines = open(EX, encoding='utf-8').read().split('\n')
    at = {}
    for i, l in enumerate(lines):
        if l and not l.startswith('#'):
            f = l.split('\t'); at[tuple(f[:3])] = i
    n_tr = n_gl = skipped = 0
    for d in decisions:
        if d.get('translation') == 'fix' and d.get('en_new', '').strip():
            k = (str(d['ext_id']), str(d['sense']), str(d['ex']))
            i = at.get(k)
            f = lines[i].split('\t') if i is not None else None
            if f is None or f[3] != d['ko']:
                skipped += 1
                print('skip (row changed or missing):', d['id'])
                continue
            new = ' '.join(d['en_new'].split())
            if f[4] != new:
                f[4] = new; lines[i] = '\t'.join(f); n_tr += 1
    open(EX, 'w', encoding='utf-8').write('\n'.join(lines))
    have = set()
    for l in open(GF, encoding='utf-8'):
        if l.strip() and not l.startswith('#'):
            f = l.split('\t'); have.add((f[0], f[1]))
    with open(GF, 'a', encoding='utf-8') as g:
        for d in decisions:
            if d.get('gloss') == 'fix' and d.get('gloss_new', '').strip():
                key = (str(d['ext_id']), str(d['sense']))
                if key in have or d['id'] not in idmap:
                    continue
                old, kd = idmap[d['id']]
                if old.rstrip().endswith('.') and len(old.split()) > 5:
                    continue  # the idmap has the sense's English definition there, not its gloss: the fix could never match
                g.write('\t'.join([key[0], key[1], kd, old, ' '.join(d['gloss_new'].split())]) + '\n')
                have.add(key); n_gl += 1
    print(f'{n_tr} translations fixed, {n_gl} gloss fixes added, {skipped} skipped')


if __name__ == '__main__':
    main(sys.argv[1:])
