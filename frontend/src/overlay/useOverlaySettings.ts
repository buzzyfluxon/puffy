import { useCallback, useEffect, useRef, useState } from 'react';
import { invoke } from '../lib/bridge';
import { messageOf } from '../lib/errors';
import { onBackendEvent } from '../lib/events';
import { SETTINGS_EVENT, type OverlaySettings } from './types';

export function useOverlaySettings() {
  const [settings, setSettings] = useState<OverlaySettings | null>(null);
  const [error, setError] = useState<string | null>(null);
  const latest = useRef<OverlaySettings | null>(null);
  latest.current = settings;

  useEffect(() => {
    invoke<OverlaySettings>('overlay_get').then(setSettings).catch(() => {});
    let unlisten: (() => void) | undefined;
    let disposed = false;
    void onBackendEvent<OverlaySettings>(SETTINGS_EVENT, setSettings).then((fn) => {
      if (disposed) fn();
      else unlisten = fn;
    });
    return () => {
      disposed = true;
      unlisten?.();
    };
  }, []);

  const update = useCallback(async (patch: Partial<OverlaySettings>): Promise<string | null> => {
    const current = latest.current;
    if (!current) return null;
    const next = { ...current, ...patch };
    setSettings(next);
    try {
      setSettings(await invoke<OverlaySettings>('overlay_set', { settings: next }));
      setError(null);
      return null;
    } catch (refused) {
      setSettings(current);
      const reason = messageOf(refused);
      if (patch.hotkey === undefined) setError(reason);
      return reason;
    }
  }, []);

  return { settings, update, error };
}
