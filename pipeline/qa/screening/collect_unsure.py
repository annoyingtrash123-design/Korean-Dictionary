"""Gather the rows the in-house Sonnet screen marked UNSURE into one-paste batches of 1,000 for outside models.
python3 -I pipeline/qa/screening/collect_unsure.py REPLIES_DIR OUT_DIR [--final]

REPLIES_DIR holds the screen replies (Cxx_sonnet.txt, lines `id | UNSURE | reason`). Rows already sent out are
listed in outside_queue.tsv (id, batch O01…, reason) next to this script, so a row is never sent twice. Full batches
of 1,000 are written as OUT_DIR/Outside_Oxx.txt (prompt_c.txt on top, the same row format as the C batches);
--final also writes the last, partial batch."""
import sys, os, re
D = os.path.dirname(os.path.abspath(__file__)); ROOT = os.path.abspath(os.path.join(D, '..', '..', '..'))
SIZE = 1000


def main(argv):
    replies, out = argv[1], argv[2]
    final = '--final' in argv
    queue_path = os.path.join(D, 'outside_queue.tsv')
    queued = {}
    if os.path.exists(queue_path):
        for l in open(queue_path, encoding='utf-8'):
            if l.strip() and not l.startswith('#'):
                rid, tag, *_ = l.rstrip('\n').split('\t'); queued[rid] = tag
    unsure = {}
    for name in sorted(os.listdir(replies)):
        if not re.match(r'C\d\d_sonnet\.txt$', name):
            continue
        for l in open(os.path.join(replies, name), encoding='utf-8'):
            f = [x.strip() for x in l.split('|')]
            if len(f) >= 2 and f[1] == 'UNSURE' and re.match(r'C\d\d-\d{4}$', f[0]):
                unsure.setdefault(f[0], f[2] if len(f) > 2 else '')
    todo = [rid for rid in sorted(unsure) if rid not in queued]
    rows = {}
    for l in open(os.path.join(ROOT, 'pipeline/data/example_en.tsv'), encoding='utf-8'):
        if l.strip() and not l.startswith('#'):
            f = l.rstrip('\n').split('\t'); rows[tuple(f[:3])] = f
    idmap = {}
    for l in open(os.path.join(D, 'batches_c1000.idmap.tsv'), encoding='utf-8'):
        if l.startswith('#'):
            continue
        rid, e, s, x, w, m, kd = l.rstrip('\n').split('\t'); idmap[rid] = ((e, s, x), w, m, kd)
    tmpl = open(os.path.join(D, 'prompt_c.txt'), encoding='utf-8').read()
    clean = lambda t: t.replace('\t', ' ').replace('\n', ' ').replace(' | ', ' / ').strip()
    n_done = len(set(queued.values()))
    os.makedirs(out, exist_ok=True)
    written = []
    with open(queue_path, 'a', encoding='utf-8') as q:
        if not queued:
            q.write('# id\toutside batch\tSonnet\'s reason for UNSURE   (written by collect_unsure.py)\n')
        while len(todo) >= SIZE or (final and todo):
            part, todo = todo[:SIZE], todo[SIZE:]
            n_done += 1
            tag = f'O{n_done:02d}'
            head = tmpl.replace('BATCH {TAG} of C{N}', f'BATCH {tag}').replace('{TAG}', tag).replace('{COUNT}', str(len(part))).replace('{FIRST}', part[0]).replace('{LAST}', part[-1])
            lines = []
            for rid in part:
                k, w, m, kd = idmap[rid]
                lines.append(' | '.join([rid, clean(w), clean(m), clean(kd), clean(rows[k][3]), clean(rows[k][4])]))
            open(os.path.join(out, f'Outside_{tag}.txt'), 'w', encoding='utf-8').write(head + f'=== DATA {tag} ===\n' + '\n'.join(lines) + f'\n=== END OF DATA {tag} ===\n')
            for rid in part:
                q.write(f'{rid}\t{tag}\t{clean(unsure[rid])}\n')
            written.append(tag)
    print(f'UNSURE rows: {len(unsure)}; already sent: {len(queued)}; waiting for a full batch: {len(todo)}; written: {" ".join(written) or "none"}')


if __name__ == '__main__':
    main(sys.argv)
