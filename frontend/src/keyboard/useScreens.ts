import { useEffect, useState } from 'react';
import { invoke } from '../lib/bridge';
import { onBackendEvent } from '../lib/events';
import { KEYBOARD_SCREENS_EVENT } from './types';

export function useScreenAnswer<T>(command: 'keyboard_monitors' | 'overlay_screen', refresh?: unknown): T | null {
  const [answer, setAnswer] = useState<T | null>(null);
  useEffect(() => {
    let unlisten: (() => void) | undefined;
    let disposed = false;
    const ask = () =>
      void invoke<T>(command)
        .then((found) => !disposed && found && setAnswer(found))
        .catch(() => {});
    ask();
    void onBackendEvent(KEYBOARD_SCREENS_EVENT, ask).then((fn) => {
      if (disposed) fn();
      else unlisten = fn;
    });
    return () => {
      disposed = true;
      unlisten?.();
    };
  }, [command, refresh]);
  return answer;
}
