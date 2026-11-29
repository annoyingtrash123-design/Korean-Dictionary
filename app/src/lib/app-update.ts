import { IS_NATIVE } from './native';

const RELEASE_API = 'https://api.github.com/repos/annoyingtrash123-design/Korean-Dictionary/releases/tags/android-latest';

/** The `version: <versionName>` line of the release body the Android workflow writes. */
export function parseReleaseVersion(body: string | null | undefined): string | null {
  const m = /^\s*version:\s*(\S+)\s*$/im.exec(body ?? '');
  return m ? m[1] : null;
}

/** The `native: <key>` line of the release body: the Android shell the APK was built with (scripts/native-key.mjs). */
export function parseReleaseNative(body: string | null | undefined): string | null {
  const m = /^\s*native:\s*(\S+)\s*$/im.exec(body ?? '');
  return m ? m[1] : null;
}

/** A new APK is needed only when its native shell differs from this one: code changes arrive as live updates
 *  (lib/live-update.ts). Releases from before live updates carry no native key: then any newer version counts. */
export function needsNewApk(latest: string | null, latestNative: string | null, current: string, native: string): boolean {
  if (!isNewerVersion(latest, current)) return false;
  return latestNative == null || latestNative !== native;
}

/** True when `latest` differs from the running build (dev builds never prompt). */
export function isNewerVersion(latest: string | null, current: string): boolean {
  return !!latest && current !== 'dev' && latest !== current;
}

/** A newer APK on the `android-latest` release that this app needs (its native shell changed), or null. */
export async function checkAppUpdate(): Promise<{ latest: string; url: string } | null> {
  if (!IS_NATIVE) return null;
  try {
    const r = await fetch(RELEASE_API, { headers: { Accept: 'application/vnd.github+json' } });
    if (!r.ok) return null;
    const j = (await r.json()) as { body?: string; html_url?: string; assets?: { name: string; browser_download_url: string }[] };
    const latest = parseReleaseVersion(j.body);
    if (!needsNewApk(latest, parseReleaseNative(j.body), __APP_VERSION__, __NATIVE_KEY__)) return null;
    const apk = j.assets?.find((a) => a.name === 'hanppuri.apk');
    return { latest: latest!, url: apk?.browser_download_url ?? j.html_url ?? '' };
  } catch {
    return null;
  }
}
