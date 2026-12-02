import { IS_NATIVE, nativeSaveFile } from '../lib/native';
import { checkAppUpdate } from '../lib/app-update';
import { checkLiveUpdate, type LiveStatus } from '../lib/live-update';
import { clearErrors, errors$, formatErrors, loadErrors, logError } from '../lib/errlog';
import { useEffect, useRef, useState } from 'preact/hooks';
import type { ComponentChildren } from 'preact';
import { settings, updateSettings, type ColorKey, type ThemeName } from '../lib/settings';
import { currentColor } from '../lib/theme';
import { FONTS } from '../lib/fonts';
import { useStore } from '../lib/store';
import { db, fetchManifest, makeReport, packStatus$, type StorageReport } from '../db/client';
import { fmtBytes, stalePacks, todayStr, update } from '../lib/app-state';
import { PackInstaller } from '../components/PackInstaller';
import { optionalPacks, packDesc, packEnabled, packLabel } from '../lib/packs';
import { cachedManifest } from '../db/client';
import { UpdateBanner } from '../components/UpdateBanner';
import { exportBackup, ImportError, importBackup, itemCount, lists, MAX_IMPORT_BYTES } from '../lib/lists';
import { useAsync } from '../lib/useAsync';
import attribution from '../assets/ATTRIBUTION.md?raw';
import { inlineParts, parseMarkdown } from '../lib/markdown';
import { bytesNeeded, fmtMB } from '../lib/storage';
import type { Manifest } from '../lib/types';
import { persisted$ } from '../lib/persist';

const THEMES: [ThemeName, string][] = [['light', 'Light'], ['dark', 'Dark'], ['system', 'System']];
const COLORS: [ColorKey, string][] = [['accent', 'Accent'], ['bg', 'Background'], ['text', 'Text'], ['hangul', 'Hangul'], ['hanja', 'Hanja']];

export function checkForUpdate(): Promise<Manifest | null> {
  return fetchManifest().then(async (m) => {
    // the engine may still be busy at launch: wait for the installed versions rather than report "up to date" on no data
    const st = packStatus$.get() ?? await db.packStatus().catch(() => undefined);
    const stale = stalePacks(st?.packs, m);
    update.set({ manifest: m, available: stale.length > 0, stale });
    return m;
  }, () => null);
}

/** Settings' line about the app's own code (Android live updates). */
const liveText = (s: LiveStatus) => s === 'ready' ? 'update downloaded, it takes effect the next time you open the app.'
  : s === 'downloading' ? 'downloading an update…' : s === 'error' ? 'could not download the update; try again later.' : 'up to date.';

export function SettingsView() {
  const s = useStore(settings);
  const st = useStore(packStatus$);
  const upd = useStore(update);
  const persisted = useStore(persisted$);
  const ls = useStore(lists);
  const [msg, setMsg] = useState('');
  const [installing, setInstalling] = useState<string[] | null>(null);
  const fileRef = useRef<HTMLInputElement>(null);
  const est = useAsync(async () => (await navigator.storage?.estimate?.()) ?? {}, [st]);
  const [theme, setTheme] = useState(s.theme);
  useEffect(() => setTheme(s.theme), [s.theme]);

  const core = st?.packs.core;
  const manifest = upd.manifest ?? cachedManifest();
  const installedIds = Object.keys(st?.packs ?? {}).filter((id) => id !== 'core' && st!.packs[id].installed);
  const optIds = [...new Set([...optionalPacks(manifest).map((p) => p.id), ...installedIds])];
  const allInstalled = ['core', ...installedIds];
  const [open, setOpenState] = useState<string[]>(loadOpenGroups);
  const toggle = (id: string) => setOpenState((o) => { const n = o.includes(id) ? o.filter((x) => x !== id) : [...o, id]; saveOpenGroups(n); return n; });
  const setColor = (k: ColorKey, v: string) => updateSettings({ colors: { ...s.colors, [k]: v } });

  const [appUpd, setAppUpd] = useState<{ latest: string; url: string } | null>(null);
  /** One button: the dictionaries, and in the Android app also the app itself (a new APK to install). */
  const doCheck = async () => {
    setMsg('Checking…'); setAppUpd(null);
    // the app-update parts must never hold up the dictionary answer: each gives up after 15 s
    const within = <T,>(p: Promise<T>, fallback: T) => Promise.race([p.catch(() => fallback), new Promise<T>((r) => setTimeout(() => r(fallback), 15_000))]);
    const [m, app, live] = await Promise.all([checkForUpdate(), IS_NATIVE ? within(checkAppUpdate(), null) : Promise.resolve(null), within(checkLiveUpdate(false), 'error' as LiveStatus)]);
    setAppUpd(app);
    if (!m) { setMsg('Could not reach the server (offline?).'); return; }
    const dict = update.get().available ? 'Dictionaries: update available.' : 'Dictionaries: up to date.';
    setMsg(IS_NATIVE ? `${dict} App: ${app ? `version ${app.latest} available (new APK).` : liveText(live)}` : dict);
  };
  const startInstall = async (ids: string[]) => { setMsg(''); const m = (await checkForUpdate()) ?? manifest; /* always the live manifest: chunk files of an older version are gone after a deploy */ if (!m) { setMsg('You need to be online to download.'); return; } update.set((u) => ({ ...u, manifest: m })); setInstalling(ids); };

  const exportFile = () => {
    if (IS_NATIVE) { nativeSaveFile(`korean-dictionary-backup-${new Date().toISOString().slice(0, 10)}.json`, exportBackup(undefined, errors$.get())).catch((e) => { logError('backup export', e); setMsg('Could not save the backup.'); }); return; }
    const url = URL.createObjectURL(new Blob([exportBackup(undefined, errors$.get())], { type: 'application/json' }));
    const a = Object.assign(document.createElement('a'), { href: url, download: `korean-dictionary-backup-${new Date().toISOString().slice(0, 10)}.json` });
    document.body.append(a); a.click(); a.remove(); setTimeout(() => URL.revokeObjectURL(url), 1000);
  };
  const importFile = async (f: File | undefined) => {
    if (!f) return;
    if (f.size > MAX_IMPORT_BYTES) { setMsg('That file is too large (limit 5 MB).'); if (fileRef.current) fileRef.current.value = ''; return; }
    try { const r = await importBackup(await f.text()); setMsg(`Imported ${r.items} item(s) and ${r.lists} new list(s).`); }
    catch (e) { if (!(e instanceof ImportError)) logError('backup-import', e); setMsg(e instanceof ImportError ? e.message : 'That file is not a valid backup.'); }
    if (fileRef.current) fileRef.current.value = '';
  };

  return (
    <div class="page settings">
      <UpdateBanner />
      <Group id="appearance" title="Appearance" open={open} onToggle={toggle}>
        <div class="seg" role="radiogroup" aria-label="Theme">
          {THEMES.map(([v, l]) => <button key={v} type="button" role="radio" aria-checked={theme === v} class={theme === v ? 'on' : ''} onClick={() => updateSettings({ theme: v, colors: {} })}>{l}</button>)}
        </div>
        <div class="colors">
          {COLORS.map(([k, l]) => (
            <label key={k} class="color"><input type="color" aria-label={`${l} colour`} value={s.colors[k] ?? currentColor(k)} onInput={(e) => setColor(k, (e.currentTarget as HTMLInputElement).value)} /><span>{l}</span></label>
          ))}
        </div>
        {Object.keys(s.colors).length > 0 && <button type="button" class="link" onClick={() => updateSettings({ colors: {} })}>Reset colours to preset</button>}
        <div class="field-row"><span>Korean font</span></div>
        <div class="fonts" role="radiogroup" aria-label="Korean font">
          {FONTS.map((f) => (
            <button key={f.id} type="button" role="radio" aria-checked={s.font === f.id} class={`font-opt${s.font === f.id ? ' on' : ''}`} onClick={() => updateSettings({ font: f.id })}>
              <span class="font-sample" lang="ko" style={{ fontFamily: f.family }}>{f.ko} 한글</span>
              <span class="font-name">{f.label}</span>
            </button>
          ))}
        </div>
        <label class="field-row"><span>Entry text size <span class="muted">{s.fontSize}px</span></span>
          <input type="range" min={14} max={26} step={1} value={s.fontSize} onInput={(e) => updateSettings({ fontSize: +(e.currentTarget as HTMLInputElement).value })} aria-label="Entry text size" /></label>
        <label class="field-row"><span>Show Korean definitions</span>
          <input type="checkbox" role="switch" checked={s.showKoDef} onChange={(e) => updateSettings({ showKoDef: (e.currentTarget as HTMLInputElement).checked })} /></label>
        <div class="preview ex"><div class="ex-ko hangul" lang="ko">저는 학교에 갑니다. <span class="hanja" lang="zh-Hant">學校</span></div><div class="ex-en">I go to school.</div></div>
      </Group>

      <Group id="dictionaries" title="Dictionaries" open={open} onToggle={toggle}>
        <div class="pack-line"><div><strong>{packLabel('core')}</strong><div class="muted small">{core ? `${fmtBytes(core.bytes)}${core.installedAt ? ` · updated ${todayStr(new Date(core.installedAt))}` : ''}` : 'Not installed'}</div></div></div>
        {optIds.map((id) => {
          const inst = st?.packs[id]; const mp = manifest?.packs.find((p) => p.id === id);
          return (
            <div key={id} class="pack-opt">
              <div class="pack-line">
                <div><strong>{packLabel(id)}</strong><div class="muted small">{packDesc(id)}</div>
                  <div class="muted small">{inst?.installed ? `${fmtBytes(inst.bytes)} on device${inst.installedAt ? ` · updated ${todayStr(new Date(inst.installedAt))}` : ''}` : mp ? `Not downloaded · ${fmtBytes(mp.gz_bytes)} download, needs about ${fmtMB(bytesNeeded([mp]))} free` : 'Not downloaded'}</div></div>
                {inst?.installed
                  ? (id === 'texts' ? <span class="muted small">Installed</span> : <input type="checkbox" role="switch" aria-label={`Use ${packLabel(id)} in search`} checked={packEnabled(s, id)} onChange={(e) => updateSettings({ packs: { ...s.packs, [id]: (e.currentTarget as HTMLInputElement).checked } })} />)
                  : <button type="button" class="btn" onClick={() => startInstall([id])}>Download</button>}
              </div>
              {inst?.installed && <button type="button" class="link danger" onClick={async () => { if (confirm(`Delete ${packLabel(id)} from this device?`)) { await db.removePack(id); updateSettings({ packs: { ...s.packs, [id]: false } }); } }}>Delete data</button>}
            </div>
          );
        })}
        {installing && manifest && <PackInstaller manifest={manifest} packIds={installing} label={upd.available && installing.every((i) => upd.stale.includes(i)) ? 'Update' : 'Download'} onDone={() => { const ids = installing; setInstalling(null); update.set((u) => ({ ...u, available: false, stale: [] })); updateSettings({ packs: { ...s.packs, ...Object.fromEntries(ids.filter((i) => i !== 'core' && !installedIds.includes(i)).map((i) => [i, true])) } }); checkForUpdate(); }} />}
      </Group>

      <Group id="data" title="Data" open={open} onToggle={toggle}>
        <dl class="facts wide">
          <dt>Dictionaries</dt><dd>{!core ? '–' : upd.stale.length ? `${upd.stale.length} to update` : 'Up to date'}</dd>
          <dt>Latest online</dt><dd>{manifest?.version ?? '–'}</dd>
          <dt>Storage used</dt><dd>{fmtBytes(est.data?.usage)}{est.data?.quota ? ` of ${fmtBytes(est.data.quota)}` : ''}</dd>
          {IS_NATIVE && <><dt>App version</dt><dd>{__APP_VERSION__}</dd></>}
          <dt>Kept when space is low</dt><dd>{IS_NATIVE ? 'Yes — kept in the app’s own storage' : persisted === true ? 'Yes — protected' : persisted === false ? 'No — add the app to your Home Screen' : '…'}</dd>
        </dl>
        <TechDetails />
        <div class="btn-row">
          <button type="button" class="btn" onClick={doCheck}>Check for updates</button>
          {upd.available && <button type="button" class="btn primary" onClick={() => startInstall(upd.stale)}>Update now</button>}
          <button type="button" class="btn" onClick={() => startInstall(allInstalled)}>Re-download</button>
        </div>
        {appUpd && <div class="btn-row"><a class="btn primary" href={appUpd.url} target="_blank" rel="noopener">Download app version {appUpd.latest}</a></div>}
        {msg && <p class="muted small" role="status">{msg}</p>}
      </Group>

      <Group id="backup" title="Backup" open={open} onToggle={toggle}>
        <p class="muted small">{ls.lists.length} list(s), {itemCount(ls)} saved item(s). Exports all your lists as a JSON file; older bookmark backups can be imported too.</p>
        <div class="btn-row">
          <button type="button" class="btn" onClick={exportFile}>Export lists</button>
          <button type="button" class="btn" onClick={() => fileRef.current?.click()}>Import…</button>
          <input ref={fileRef} type="file" accept="application/json,.json" hidden aria-label="Import backup file" onChange={(e) => importFile((e.currentTarget as HTMLInputElement).files?.[0])} />
        </div>
      </Group>

      <Group id="about" title="About & licences" open={open} onToggle={toggle}>
        <Markdown src={attribution} />
      </Group>
    </div>
  );
}

function Markdown({ src }: { src: string }) {
  const inline = (t: string) => inlineParts(t).map((p, i) => (p.href ? <a key={i} href={p.href} target="_blank" rel="noopener noreferrer">{p.text}</a> : <span key={i}>{p.text}</span>));
  return (
    <div class="licence">
      {parseMarkdown(src).map((b, i) =>
        b.t === 'h' ? (b.level <= 1 ? null : <h3 key={i}>{inline(b.text)}</h3>)
        : b.t === 'ul' ? <ul key={i} class="plain small">{b.items.map((it, j) => <li key={j}>{inline(it)}</li>)}</ul>
        : <p key={i} class="small">{inline(b.text)}</p>)}
    </div>
  );
}

/** Storage diagnostics, always available: proof that the data is in place (and, if it ever goes
 *  missing, the evidence of why). Loaded when opened. */
function TechDetails() {
  const [r, setR] = useState<StorageReport | null>(null);
  const st = useStore(packStatus$);
  const packs = Object.values(st?.packs ?? {}).filter((p) => p.installed).map((p) => `  ${p.id} ${p.version ?? ''} · ${fmtBytes(p.bytes)}`).join('\n');
  const errs = useStore(errors$);
  const [copied, setCopied] = useState('');
  const copy = async () => {
    try { await navigator.clipboard.writeText(formatErrors(errs)); setCopied('Copied.'); }
    catch (e) { logError('clipboard', e); setCopied('Could not copy.'); }
  };
  return (
    <details class="small diag" onToggle={(e) => { if ((e.currentTarget as HTMLDetailsElement).open) { makeReport().then(setR, () => setR(null)); void loadErrors(); } }}>
      <summary>Technical details</summary>
      <pre>{r ? `storage in use: ${r.usageMB ?? '?'} MB · protected: ${r.persisted}\nlast working: ${r.lastOk ?? 'unknown'}\napp: ${r.build}\ninstalled:\n${packs || '  (none)'}\n${r.diag}` : 'Loading…'}</pre>
      <details class="errlog">
        <summary>Recent errors ({errs.length})</summary>
        <p class="muted">Kept only on this device; never sent anywhere.</p>
        {errs.length === 0 ? <p class="muted">No errors recorded.</p> : <pre>{formatErrors(errs)}</pre>}
        <div class="field-row">
          <button type="button" class="link" disabled={!errs.length} onClick={copy}>Copy</button>
          <button type="button" class="link" disabled={!errs.length} onClick={() => { void clearErrors(); setCopied(''); }}>Clear</button>
          <span class="muted" role="status">{copied}</span>
        </div>
      </details>
    </details>
  );
}

const OPEN_KEY = 'kd.settings.open';
/** Sections left open, remembered; on a first visit only Appearance is open. */
const DEFAULT_OPEN = ['appearance'];
function loadOpenGroups(): string[] { try { const raw = localStorage.getItem(OPEN_KEY); if (raw == null) return DEFAULT_OPEN; const v = JSON.parse(raw); return Array.isArray(v) ? v.filter((x) => typeof x === 'string') : []; } catch { return DEFAULT_OPEN; /* storage unavailable or unparsable: the default sections */ } }
function saveOpenGroups(v: string[]) { try { localStorage.setItem(OPEN_KEY, JSON.stringify(v)); } catch { /* storage unavailable */ } }

/** A collapsible settings section. Closed sections stay mounted (hidden), so a download keeps running. */
function Group({ id, title, open, onToggle, children }: { id: string; title: string; open: string[]; onToggle: (id: string) => void; children: ComponentChildren }) {
  const on = open.includes(id);
  return (
    <section class="group">
      <h2 class="set-h"><button type="button" class="set-fold" aria-expanded={on} aria-controls={`set-${id}`} onClick={() => onToggle(id)}><span class="rd-chev" aria-hidden="true" /><span>{title}</span></button></h2>
      <div id={`set-${id}`} class="set-body" hidden={!on}>{children}</div>
    </section>
  );
}

