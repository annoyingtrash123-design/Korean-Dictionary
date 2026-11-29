import type { CapacitorConfig } from '@capacitor/cli';

// Android app: the same web app, run in the app's own WebView. Its storage (dictionaries, bookmarks)
// lives in the app's private folder, so clearing Chrome cannot touch it.
// Build: BASE_PATH=/ VITE_NATIVE=1 npm run build && npx cap sync android  (CI: .github/workflows/android.yml)
const config: CapacitorConfig = {
  appId: 'app.hanppuri.dictionary',
  appName: '한뿌리',
  webDir: 'dist',
  android: { backgroundColor: '#294d38' },
  server: { androidScheme: 'https' },
  plugins: {
    // Live updates of the app's code without a new APK (src/lib/live-update.ts): self-hosted on our own Pages site.
    // Manual mode only: no Capgo cloud, no update server, no statistics sent anywhere. A downloaded bundle that does not
    // confirm it started (notifyAppReady) within appReadyTimeout is rolled back to the last working one.
    CapacitorUpdater: { autoUpdate: false, statsUrl: '', appReadyTimeout: 10000, resetWhenUpdate: true },
  },
};

export default config;
