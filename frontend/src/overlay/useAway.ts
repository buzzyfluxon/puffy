import { useEffect, useState } from 'react';
import { invoke } from '../lib/bridge';
import { onBackendEvent } from '../lib/events';
import { IDLE_EVENT } from './types';

export function useAway(): boolean {
  const [away, setAway] = useState(false);
  useEffect(() => {
    let unlisten: (() => void) | undefined;
    let disposed = false;
    let heard = false;
    void onBackendEvent<boolean>(IDLE_EVENT, (now) => {
      heard = true;
      setAway(now);
    }).then((fn) => {
      if (disposed) fn();
      else unlisten = fn;
    });
    invoke<boolean>('overlay_idle')
      .then((now) => !disposed && !heard && setAway(now === true))
      .catch(() => {});
    return () => {
      disposed = true;
      unlisten?.();
    };
  }, []);
  return away;
}
