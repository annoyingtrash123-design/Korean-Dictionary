/** Build time of the app (UTC, minutes), set by vite.config.ts. */
declare const __BUILD__: string;

/** versionName of the Android app build (env ANDROID_VERSION_NAME at build time), 'dev' otherwise. */
declare const __APP_VERSION__: string;
/** Android live updates: the code bundle's version (the commit it was built from) and the APK it fits. */
declare const __BUNDLE_VERSION__: string;
declare const __NATIVE_KEY__: string;
