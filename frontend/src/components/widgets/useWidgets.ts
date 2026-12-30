import { useEffect, useMemo } from 'react';
import { useControlLevel } from '../../stores/controlLevel';
import type { ControlLevel } from '../../stores/controlLevel';
import { useUiStore } from '../../stores/uiStore';
import { useWidgetsStore } from '../../stores/widgetsStore';
import type { WidgetOptions } from '../../types/widgets';

const REFRESH_MS = 4000;

export function useWidgetRefresh() {
  const refresh = useWidgetsStore((s) => s.refresh);
  useEffect(() => {
    void refresh();
    const timer = window.setInterval(() => {
      if (!document.hidden) void refresh();
    }, REFRESH_MS);
    return () => window.clearInterval(timer);
  }, [refresh]);
}

export function useWidgetOptions(): WidgetOptions | null {
  const saved = useWidgetsStore((s) => s.status?.options ?? null);
  const pending = useWidgetsStore((s) => s.pending);
  return useMemo(() => (saved ? { ...saved, ...pending } : null), [saved, pending]);
}

export function useSwitchLevel(): (level: ControlLevel) => void {
  const setLevel = useControlLevel((s) => s.setLevel);
  const navigate = useUiStore((s) => s.navigate);
  return (level) => {
    setLevel(level);
    navigate('widgets');
  };
}
