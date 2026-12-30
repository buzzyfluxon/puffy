import type { ReactNode } from 'react';
import { useMasonrySpan } from '../../lib/useMasonry';

export function MasonryCell({ className, children }: { className?: string | undefined; children: ReactNode }) {
  const ref = useMasonrySpan<HTMLDivElement>();
  return (
    <div ref={ref} className={className}>
      {children}
    </div>
  );
}
