import { useEffect, useState } from 'react';
import { SNAPSHOT_EVENT, onBackendEvent } from '../lib/events';
import type { SystemSnapshot } from '../types/metrics';

export function useLiveSnapshot(): SystemSnapshot | null {
  const [snapshot, setSnapshot] = useState<SystemSnapshot | null>(null);
  useEffect(() => {
    let unlisten: (() => void) | undefined;
    let disposed = false;
    void onBackendEvent<SystemSnapshot>(SNAPSHOT_EVENT, setSnapshot).then((fn) => {
      if (disposed) fn();
      else unlisten = fn;
    });
    return () => {
      disposed = true;
      unlisten?.();
    };
  }, []);
  return snapshot;
}
