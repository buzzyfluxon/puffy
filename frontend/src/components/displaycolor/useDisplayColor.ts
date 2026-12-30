import { useCallback, useEffect, useRef, useState } from 'react';
import { invoke } from '../../lib/bridge';
import { messageOf } from '../../lib/errors';
import { DISPLAY_COLOR_EVENT, onBackendEvent } from '../../lib/events';
import type { DisplayColorState, Grade } from '../../types/displayColor';
import { NEUTRAL } from './grade';

export const PREVIEW_EVERY_MS = 70;

interface Draft {
  keys: string[];
  grade: Grade;
}

export function useDisplayColor() {
  const [state, setState] = useState<DisplayColorState | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [draft, setDraft] = useState<Draft | null>(null);
  const [comparing, setComparing] = useState(false);
  const dirty = useRef<Draft | null>(null);
  const timer = useRef<number | undefined>(undefined);
  const queue = useRef<Promise<unknown>>(Promise.resolve());
  const held = useRef(false);
  const commits = useRef(0);

  const send = useCallback((command: string, args?: Record<string, unknown>, failed?: (why: string) => void) => {
    const next = queue.current.then(async () => {
      try {
        const answer = await invoke<DisplayColorState | null>(command, args);
        if (answer) setState(answer);
        setError(null);
        return true;
      } catch (failure) {
        (failed ?? setError)(messageOf(failure));
        return false;
      }
    });
    queue.current = next;
    return next;
  }, []);

  const load = useCallback(() => void send('display_color_state'), [send]);

  useEffect(() => {
    load();
    let stop = () => {};
    let gone = false;
    void onBackendEvent(DISPLAY_COLOR_EVENT, load).then((unlisten) => (gone ? unlisten() : (stop = unlisten)));
    window.addEventListener('focus', load);
    return () => {
      gone = true;
      stop();
      window.removeEventListener('focus', load);
      window.clearTimeout(timer.current);
      if (dirty.current || held.current) void invoke('display_color_revert').catch(() => {});
    };
  }, [load]);

  const slide = useCallback(
    (keys: string[], grade: Grade) => {
      dirty.current = { keys, grade };
      setDraft(dirty.current);
      timer.current ??= window.setTimeout(() => {
        timer.current = undefined;
        if (dirty.current) void send('display_color_preview', { ...dirty.current });
      }, PREVIEW_EVERY_MS);
    },
    [send],
  );

  const commit = useCallback(
    async (given?: Draft) => {
      const wanted = given ?? dirty.current;
      if (!wanted) return;
      dirty.current = null;
      window.clearTimeout(timer.current);
      timer.current = undefined;
      setDraft(wanted);
      const mine = ++commits.current;
      await send('display_color_commit', { ...wanted });
      if (!dirty.current && mine === commits.current) setDraft(null);
    },
    [send],
  );

  const compare = useCallback(
    (keys: string[], on: boolean) => {
      if (held.current === on) return;
      held.current = on;
      setComparing(on);
      if (on) void send('display_color_preview', { keys, grade: NEUTRAL });
      else void send('display_color_revert');
    },
    [send],
  );

  return { state, error, draft, comparing, send, slide, commit, compare, load };
}
