import { useVirtualizer } from '@tanstack/react-virtual';
import { useRef } from 'react';
import type { ReactNode } from 'react';
import { cn } from '../../lib/cn';

export function VirtualList<T>({
  items,
  rowHeight,
  renderRow,
  getKey,
  className,
  label,
  overscan = 8,
}: {
  items: T[];
  rowHeight: number | ((item: T, index: number) => number);
  renderRow: (item: T, index: number) => ReactNode;
  getKey: (item: T, index: number) => string | number;
  className?: string;
  label: string;
  overscan?: number;
}) {
  const scrollRef = useRef<HTMLDivElement>(null);
  const heightOf = (index: number) => {
    const item = items[index];
    if (typeof rowHeight === 'number') return rowHeight;
    return item === undefined ? 0 : rowHeight(item, index);
  };
  const virtualizer = useVirtualizer({
    count: items.length,
    getScrollElement: () => scrollRef.current,
    estimateSize: heightOf,
    overscan,
    getItemKey: (index) => {
      const item = items[index];
      return item === undefined ? index : getKey(item, index);
    },
  });
  return (
    <div ref={scrollRef} className={cn('min-h-0 overflow-auto', className)} role="list" aria-label={label}>
      <div className="relative w-full" style={{ height: virtualizer.getTotalSize() }}>
        {virtualizer.getVirtualItems().map((row) => {
          const item = items[row.index];
          if (item === undefined) return null;
          return (
            <div
              key={row.key}
              role="listitem"
              className="absolute left-0 top-0 w-full"
              style={{ height: row.size, transform: `translateY(${row.start}px)` }}
            >
              {renderRow(item, row.index)}
            </div>
          );
        })}
      </div>
    </div>
  );
}
