import { describe, expect, it, vi } from 'vitest';
import { decide, downloadArgs, plugin } from './live-update';

// Like a real Capacitor plugin: a proxy that forwards every property, `then` included, to native code (which rejects).
vi.mock('@capgo/capacitor-updater', () => ({
  CapacitorUpdater: new Proxy({}, {
    // native `then` returns a rejected promise and never calls back: a promise resolved with the plugin hangs forever
    get: (_t, prop) => (prop === 'then' ? () => Promise.reject(new Error('"CapacitorUpdater.then()" is not implemented on android')).catch(() => undefined) : async () => ({ prop })),
  }),
}));

describe('live update plugin loading', () => {
  it('resolves even though the plugin answers every property, `then` included (the bug that blocked updates)', { timeout: 2000 }, async () => {
    const { up } = await plugin();
    await expect(up.notifyAppReady()).resolves.toEqual({ prop: 'notifyAppReady' });
  });
});
import { needsNewApk, parseReleaseNative } from './app-update';

const R = (version: string, native = 'n1', url = 'https://x/app/bundle-1.zip') => ({ version, native, url });

describe('live update decision', () => {
  it('downloads a newer bundle built for this APK', () => expect(decide(R('b2'), 'b1', 'n1')).toBe('bundle'));
  it('does nothing when this bundle is the published one', () => expect(decide(R('b1'), 'b1', 'n1')).toBe('none'));
  it('asks for a new APK when the native shell changed', () => expect(decide(R('b2', 'n2'), 'b1', 'n1')).toBe('apk'));
  it('never updates a dev build or without a published bundle', () => {
    expect(decide(R('b2'), 'dev', 'n1')).toBe('none');
    expect(decide(null, 'b1', 'n1')).toBe('none');
    expect(decide(R('b2', 'n1', ''), 'b1', 'n1')).toBe('none');
  });
});

describe('new APK prompt', () => {
  it('reads the native key from the release notes', () => expect(parseReleaseNative('Hanppuri\n\nversion: 2026.11.29-30\nnative: abc123\n')).toBe('abc123'));
  it('only when the native shell differs (code changes come as live updates)', () => {
    expect(needsNewApk('v2', 'n1', 'v1', 'n1')).toBe(false);
    expect(needsNewApk('v2', 'n2', 'v1', 'n1')).toBe(true);
  });
  it('old releases without a native key: any newer version counts; same version never', () => {
    expect(needsNewApk('v2', null, 'v1', 'n1')).toBe(true);
    expect(needsNewApk('v1', null, 'v1', 'n1')).toBe(false);
  });
});

describe('download arguments', () => {
  const sum = 'a'.repeat(64);
  it('pass the checksum the plugin requires', () =>
    expect(downloadArgs({ version: 'v2', native: 'n', url: 'https://x/app/b.zip', checksum: sum })).toEqual({ url: 'https://x/app/b.zip', version: 'v2', checksum: sum }));
  it('refuse a bundle without a valid checksum (the plugin would reject it: "Checksum required")', () => {
    expect(downloadArgs({ version: 'v2', native: 'n', url: 'https://x/app/b.zip' })).toBeNull();
    expect(downloadArgs({ version: 'v2', native: 'n', url: 'https://x/app/b.zip', checksum: 'abc' })).toBeNull();
  });
});
