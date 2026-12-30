import type { CSSProperties } from 'react';
import type { WidgetOptions } from '../../types/widgets';
import { RealPanel } from './RealWidgets';
import type { Rendering } from './rendering';
import { useWallpaper } from './useWallpaper';

const MARGIN = 28;

export function WidgetTile({ view, rendering, options }: { view: string; rendering: Rendering; options: WidgetOptions }) {
  const wallpaper = useWallpaper();
  const width = rendering.layers[view]?.at[2] ?? 0;
  return (
    <div className="overflow-hidden rounded-[16px] border border-[var(--glass-border)]" style={{ containerType: 'inline-size', background: 'var(--mesh)' }}>
      <div
        className="grid place-items-center bg-cover bg-center"
        style={
          {
            '--u': `min(1px, ${100 / (width + 2 * MARGIN)}cqw)`,
            padding: `calc(var(--u) * ${MARGIN}) 0`,
            backgroundColor: wallpaper.color ?? undefined,
            backgroundImage: wallpaper.image ? `url("${wallpaper.image}")` : undefined,
          } as CSSProperties
        }
      >
        <RealPanel rendering={rendering} options={options} name={view} />
      </div>
    </div>
  );
}
