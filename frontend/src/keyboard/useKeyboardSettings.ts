import { useCallback, useEffect, useRef, useState } from 'react';
import { invoke } from '../lib/bridge';
import { messageOf } from '../lib/errors';
import { onBackendEvent } from '../lib/events';
import { KEYBOARD_PREVIEW_EVENT, KEYBOARD_SETTINGS_EVENT, type KeyboardSettings } from './types';

export function useKeyboardSettings(screen = false) {
  const [settings, setSettings] = useState<KeyboardSettings | null>(null);
  const [letters, setLetters] = useState<Record<number, string>>({});
  const [error, setError] = useState<string | null>(null);
  const latest = useRef<KeyboardSettings | null>(null);
  latest.current = settings;
  const frame = useRef(0);
  const dirty = useRef(false);

  useEffect(() => {
    invoke<KeyboardSettings>('keyboard_get').then(setSettings).catch(() => {});
    invoke<Record<number, string>>('keyboard_labels').then((found) => setLetters(found ?? {})).catch(() => {});
    const unlisten: (() => void)[] = [];
    let disposed = false;
    const events = screen ? [KEYBOARD_SETTINGS_EVENT, KEYBOARD_PREVIEW_EVENT] : [KEYBOARD_SETTINGS_EVENT];
    for (const event of events) {
      void onBackendEvent<KeyboardSettings>(event, setSettings).then((fn) => {
        if (disposed) fn();
        else unlisten.push(fn);
      });
    }
    return () => {
      disposed = true;
      unlisten.forEach((fn) => fn());
      cancelAnimationFrame(frame.current);
    };
  }, [screen]);

  const update = useCallback(async (patch: Partial<KeyboardSettings>) => {
    const current = latest.current;
    if (!current) return;
    const next = { ...current, ...patch };
    latest.current = next;
    setSettings(next);
    cancelAnimationFrame(frame.current);
    frame.current = 0;
    dirty.current = false;
    try {
      await invoke<KeyboardSettings>('keyboard_set', { settings: next });
      setError(null);
    } catch (refused) {
      setSettings(current);
      setError(messageOf(refused));
    }
  }, []);

  const preview = useCallback((patch: Partial<KeyboardSettings>) => {
    const current = latest.current;
    if (!current) return;
    latest.current = { ...current, ...patch };
    dirty.current = true;
    setSettings(latest.current);
    frame.current ||= requestAnimationFrame(() => {
      frame.current = 0;
      invoke('keyboard_preview', { settings: latest.current }).catch(() => {});
    });
  }, []);

  const commit = useCallback(() => {
    if (dirty.current) void update({});
  }, [update]);

  return { settings, letters, update, preview, commit, error };
}
