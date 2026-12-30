import { motion } from 'motion/react';
import type { MotionStyle } from 'motion/react';
import type { CSSProperties, ReactNode } from 'react';
import { cn } from '../../lib/cn';
import { fadeRise } from '../../lib/motion';

export interface GlassCardProps {
  children?: ReactNode;
  className?: string;
  eyebrow?: ReactNode;
  title?: ReactNode;
  subtitle?: ReactNode;
  actions?: ReactNode;
  liquid?: boolean;
  span?: number;
  rows?: number;
  padded?: boolean;
  as?: 'section' | 'div' | 'article';
  'aria-label'?: string;
  style?: CSSProperties;
}

export function GlassCard({
  children,
  className,
  eyebrow,
  title,
  subtitle,
  actions,
  liquid = false,
  span,
  rows,
  padded = true,
  as = 'section',
  style,
  ...rest
}: GlassCardProps) {
  const Component = motion[as];
  const placement = {
    ...(span !== undefined ? { '--span': span } : {}),
    ...(rows !== undefined ? { '--rows': rows } : {}),
  } as CSSProperties;
  const hasHeader = eyebrow !== undefined || title !== undefined || actions !== undefined;
  return (
    <Component
      variants={fadeRise}
      initial="hidden"
      animate="show"
      className={cn('panel glass flex min-w-0 flex-col', liquid && 'liquid', padded && 'p-5', className)}
      style={{ ...placement, ...style } as MotionStyle}
      aria-label={rest['aria-label']}
    >
      {hasHeader && (
        <header className="mb-3 flex items-start justify-between gap-3">
          <div className="min-w-0">
            {eyebrow !== undefined && <p className="label-caps mb-1">{eyebrow}</p>}
            {title !== undefined && (
              <h2 className="truncate font-display text-[17px] font-semibold tracking-tight text-text">{title}</h2>
            )}
            {subtitle !== undefined && <p className="mt-0.5 text-[12px] text-muted">{subtitle}</p>}
          </div>
          {actions !== undefined && <div className="flex shrink-0 items-center gap-2">{actions}</div>}
        </header>
      )}
      {children}
    </Component>
  );
}
