// The Android app's "native key": a short hash of everything a code bundle cannot change by itself — the Capacitor
// plugins (package.json), capacitor.config.ts and the hand-kept Android files. A live-update bundle installs only on an
// APK with the same key; when the key changes, the app offers a new APK instead (src/lib/live-update.ts).
// `node scripts/native-key.mjs` prints it (CI writes it into bundle.json and the android-latest release notes).
import { createHash } from 'node:crypto';
import { existsSync, readFileSync, readdirSync, statSync } from 'node:fs';
import { dirname, join, relative } from 'node:path';
import { fileURLToPath } from 'node:url';

const APP = join(dirname(fileURLToPath(import.meta.url)), '..');
const files = (dir) => existsSync(dir)
  ? readdirSync(dir).flatMap((n) => { const p = join(dir, n); return statSync(p).isDirectory() ? files(p) : [p]; }).sort()
  : [];

export function nativeKey() {
  const pkg = JSON.parse(readFileSync(join(APP, 'package.json'), 'utf8'));
  const deps = Object.entries({ ...pkg.dependencies, ...pkg.devDependencies })
    .filter(([n]) => n.startsWith('@capacitor') || n.startsWith('@capgo/') || n.startsWith('@capacitor-community/'))
    .sort(([a], [b]) => a.localeCompare(b));
  const h = createHash('sha256').update(JSON.stringify(deps));
  for (const f of [join(APP, 'capacitor.config.ts'), join(APP, 'android/app/build.gradle'),
    join(APP, 'android/app/src/main/AndroidManifest.xml'), ...files(join(APP, 'android/app/src/main/java'))]) {
    if (existsSync(f)) h.update(relative(APP, f)).update(readFileSync(f));
  }
  return h.digest('hex').slice(0, 12);
}

if (process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1]) console.log(nativeKey());
