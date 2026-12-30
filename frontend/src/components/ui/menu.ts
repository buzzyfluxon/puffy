import { useCallback, useState } from 'react';
import type { ComponentType } from 'react';

type IconType = ComponentType<{ size?: number; className?: string; 'aria-hidden'?: boolean }>;

export type MenuEntry =
  | {
      kind?: 'item';
      id: string;
      label: string;
      icon?: IconType;
      shortcut?: string;
      danger?: boolean;
      disabled?: boolean;
      onSelect?: () => void;
      submenu?: MenuEntry[];
    }
  | { kind: 'separator'; id: string }
  | { kind: 'label'; id: string; label: string };

export type ItemEntry = Extract<MenuEntry, { label: string; kind?: 'item' }>;

export interface MenuPosition {
  x: number;
  y: number;
  flipX?: number;
}

export function isItem(entry: MenuEntry): entry is ItemEntry {
  return entry.kind === undefined || entry.kind === 'item';
}

export function isEnabled(entry: MenuEntry | undefined): entry is ItemEntry {
  return entry !== undefined && isItem(entry) && !entry.disabled;
}

export function nextEnabledIndex(entries: MenuEntry[], from: number, step: 1 | -1): number {
  const count = entries.length;
  for (let offset = 1; offset <= count; offset += 1) {
    const index = (((from + step * offset) % count) + count) % count;
    if (isEnabled(entries[index])) return index;
  }
  return -1;
}

export function useContextMenu() {
  const [position, setPosition] = useState<MenuPosition | null>(null);
  const close = useCallback(() => setPosition(null), []);
  const openAt = useCallback((next: MenuPosition) => setPosition(next), []);
  const onContextMenu = useCallback((event: React.MouseEvent) => {
    event.preventDefault();
    event.stopPropagation();
    setPosition({ x: event.clientX, y: event.clientY });
  }, []);
  const onKeyDown = useCallback((event: React.KeyboardEvent<HTMLElement>) => {
    if (event.key === 'ContextMenu' || (event.shiftKey && event.key === 'F10')) {
      event.preventDefault();
      const rect = event.currentTarget.getBoundingClientRect();
      setPosition({ x: rect.left + 16, y: rect.bottom - 4 });
    }
  }, []);
  return { position, openAt, close, bind: { onContextMenu, onKeyDown } };
}
