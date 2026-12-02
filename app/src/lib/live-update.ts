import { DATA_BASE, IS_NATIVE } from './native';
import { createStore } from './store';
import { logError } from './errlog';
import { showToast } from './toast';

/** Android app: new versions of the app's own code arrive without a new APK. Each deploy publishes
 *  `app/bundle.json` (+ the zipped code bundle) next to `data/` on the Pages site; the app downloads a newer bundle in
 *  the background and it takes over the next time the app is closed or put in the background
 *  (@capgo/capacitor-updater, manual mode, nothing sent to any outside service). A bundle only installs on an APK
 *  with the same native key (the Capacitor plugins and Android files it was built for); otherwise the app offers a
 *  new APK as before. A bundle that fails to start is rolled back by the plugin (it never confirmed notifyAppReady). */

export interface RemoteBundle { version: string; native: string; url: string; checksum?: string }

/** What the plugin's download needs: it refuses a bundle without the zip's SHA-256 ("Checksum required"). */
export function downloadArgs(r: RemoteBundle): { url: string; version: string; checksum: string } | null {
  return r.url && r.version && r.checksum && /^[0-9a-f]{64}$/i.test(r.checksum) ? { url: r.url, version: r.version, checksum: r.checksum } : null;
}
export type LiveStatus = 'idle' | 'checking' | 'up-to-date' | 'downloading' | 'ready' | 'needs-apk' | 'offline' | 'error';

export const live$ = createStore<{ status: LiveStatus; version?: string }>({ status: 'idle' });

export const BUNDLE_JSON = () => new URL(DATA_BASE + 'app/bundle.json', location.origin).toString();

/** What to do with the published bundle: nothing, download it, or (native shell changed) ask for a new APK. */
export function decide(remote: RemoteBundle | null, bundle: string, native: string): 'none' | 'bundle' | 'apk' {
  if (!remote || !remote.version || bundle === 'dev' || remote.version === bundle) return 'none';
  if (remote.native !== native) return 'apk';
  return remote.url ? 'bundle' : 'none';
}

type Updater = typeof import('@capgo/capacitor-updater').CapacitorUpdater;
let updater: Promise<{ up: Updater }> | null = null;
/** The plugin, wrapped: a Capacitor plugin is a proxy that forwards EVERY property to native code, `then` included,
 *  so resolving a promise with it directly makes the promise call `CapacitorUpdater.then()`, which fails on Android
 *  ("not implemented") and the update never ran (the 2026-12 bug). Never return a plugin from a promise unwrapped. */
export const plugin = () => (updater ??= import('@capgo/capacitor-updater').then((m) => ({ up: m.CapacitorUpdater })));

/** At every start of the Android app: confirm this bundle works (or the plugin rolls it back), then look for a newer one. */
export async function startLiveUpdate(): Promise<void> {
  if (!IS_NATIVE) return;
  try {
    await (await plugin()).up.notifyAppReady();
  } catch (e) {
    logError('live update: notifyAppReady', e);
  }
  if (navigator.onLine) void checkLiveUpdate(false);
}

let running: Promise<LiveStatus> | null = null;

/** Check for, download and stage a newer code bundle; `announce` shows a toast when one is ready (Settings asks). */
export function checkLiveUpdate(announce = true): Promise<LiveStatus> {
  if (!IS_NATIVE) return Promise.resolve('idle');
  running ??= run(announce).finally(() => { running = null; });
  return running;
}

async function run(announce: boolean): Promise<LiveStatus> {
  const set = (status: LiveStatus, version?: string) => { live$.set({ status, version }); return status; };
  if (live$.get().status === 'ready') return 'ready';
  set('checking');
  let remote: RemoteBundle | null = null;
  try {
    const r = await fetch(BUNDLE_JSON(), { cache: 'no-store' });
    if (!r.ok) return set('error');
    remote = (await r.json()) as RemoteBundle;
  } catch {
    return set(navigator.onLine ? 'error' : 'offline');
  }
  const what = decide(remote, __BUNDLE_VERSION__, __NATIVE_KEY__);
  if (what === 'none') return set('up-to-date');
  if (what === 'apk') return set('needs-apk', remote!.version);
  try {
    const { up } = await plugin();
    set('downloading', remote!.version);
    const have = (await up.list()).bundles.find((b) => b.version === remote!.version && b.status !== 'error');
    const args = downloadArgs(remote!);
    if (!have && !args) return set('error', remote!.version);   // a bundle.json from before checksums: nothing to install
    const b = have ?? (await up.download(args!));
    await up.next({ id: b.id });
    set('ready', remote!.version);
    if (announce) showToast('App update downloaded: it takes effect the next time you open the app.');
    return 'ready';
  } catch (e) {
    logError('live update: download', e);
    return set('error', remote!.version);
  }
}
