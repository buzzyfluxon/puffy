import { ImageOff } from 'lucide-react';
import { AnimatePresence, motion } from 'motion/react';
import type { CSSProperties } from 'react';
import { cn } from '../../lib/cn';
import { springSoft } from '../../lib/motion';
import { useWidgetsStore } from '../../stores/widgetsStore';
import type { WidgetOptions } from '../../types/widgets';
import { IslandPicture, RealGlass, RealPanel } from './RealWidgets';
import { islandInfo } from './catalog';
import { appsInMiddle, balanced, SIZE } from './fit';
import { gathered, runs, together } from './groups';
import { css, islandLayer, realBarWidth, u, useRendering } from './rendering';
import type { Rendering } from './rendering';
import { useWallpaper } from './useWallpaper';

const PANELS = ['quick', 'home', 'start'];
const PANELS_WIDTH = 1640;

function pixelSize(rendering: Rendering, options: WidgetOptions, order: string[], panels: boolean): number {
  const wanted = (panels ? 0.97 : 1.25) * SIZE[options.size];
  const apps = order.indexOf('apps');
  const width = (islands: string[]) => realBarWidth(rendering, islands);
  const bar = options.appsInMiddle && apps >= 0 ? width(['apps']) + 2 * Math.max(width(order.slice(0, apps)), width(order.slice(apps + 1))) : width(order);
  const room = 1860 / Math.max(bar, panels ? PANELS_WIDTH : 0);
  return (Math.min(wanted, room) * 100) / 1920;
}

function useOrder(options: WidgetOptions): string[] {
  const tray = useWidgetsStore((s) => s.status?.trayIcons ?? 0);
  const islands = gathered(options.islands, options).filter((id) => id !== 'tray' || tray > 0);
  return options.appsInMiddle ? balanced(islands, tray, window.screen.width / SIZE[options.size], together(options)) : islands;
}

function Section({ id, options, rendering }: { id: string; options: WidgetOptions; rendering: Rendering }) {
  const { icon: Icon } = islandInfo(id);
  return islandLayer(rendering, id) ? (
    <IslandPicture rendering={rendering} options={options} id={id} />
  ) : (
    <span style={{ display: 'grid', placeItems: 'center', height: u(40), width: u(46), color: css(rendering.layers.palette.text) }}>
      <Icon size={u(18)} aria-hidden />
    </span>
  );
}

function Island({ ids, options, rendering }: { ids: string[]; options: WidgetOptions; rendering: Rendering }) {
  return (
    <motion.div layout transition={springSoft} initial={{ opacity: 0, scale: 0.7 }} animate={{ opacity: 1, scale: 1 }} exit={{ opacity: 0, scale: 0.7 }}>
      <RealGlass rendering={rendering} options={options} radius={23}>
        <div style={{ display: 'flex', alignItems: 'center', gap: u(2) }}>
          {ids.map((id) => <Section key={id} id={id} options={options} rendering={rendering} />)}
        </div>
      </RealGlass>
    </motion.div>
  );
}

function Islands({ options, order, rendering }: { options: WidgetOptions; order: string[]; rendering: Rendering }) {
  const tray = useWidgetsStore((s) => s.status?.trayIcons ?? 0);
  const corner = order.at(-1) === 'show-desktop';
  const islands = corner ? order.slice(0, -1) : order;
  const one = together(options);
  const middle = islands.filter((id) => id === 'apps' || one(id, 'apps'));
  const apps = appsInMiddle(islands, tray, window.screen.width / SIZE[options.size], one) ? islands.indexOf(middle[0] ?? 'apps') : -1;
  const show = (ids: string[]) => (
    <AnimatePresence initial={false} mode="popLayout">
      {runs(ids, options).map((all) => (
        <Island key={all[0]} ids={all} options={options} rendering={rendering} />
      ))}
    </AnimatePresence>
  );
  const button = corner && <div className="absolute" style={{ right: u(10) }}>{show(['show-desktop'])}</div>;
  if (!options.appsInMiddle || apps < 0) return <>{show(islands)}{button}</>;
  const side = (justifyContent: string): CSSProperties => ({ display: 'flex', flex: '1 1 0', gap: u(8), justifyContent });
  return (
    <>
      <div style={side('flex-end')}>{show(islands.slice(0, apps))}</div>
      {show(middle)}
      <div style={side('flex-start')}>{show(islands.slice(apps + middle.length))}</div>
      {button}
    </>
  );
}

function Desktop({ rendering, options, panels }: { rendering: Rendering; options: WidgetOptions; panels: boolean }) {
  const top = options.edge === 'top';
  const order = useOrder(options);
  const hidden = options.hide === 'always';
  return (
    <div
      className="absolute inset-0 flex"
      style={{ '--u': `${pixelSize(rendering, options, order, panels)}cqw`, flexDirection: top ? 'column-reverse' : 'column' } as CSSProperties}
    >
      <div className="flex min-h-0 flex-1 justify-center" style={{ alignItems: top ? 'flex-start' : 'flex-end', gap: u(48), padding: u(10) }}>
        {panels &&
          PANELS.filter((name) => name !== 'start' || options.winKey).map((name) => <RealPanel key={name} name={name} rendering={rendering} options={options} />)}
      </div>
      <div
        className="relative flex justify-center transition-[opacity,transform] duration-300"
        style={{ gap: u(8), padding: `${u(10)} 0`, opacity: hidden ? 0.45 : 1, transform: hidden ? `translateY(${top ? '-55%' : '55%'})` : undefined }}
      >
        {options.barGlass === 'always' && (
          <RealGlass rendering={rendering} options={{ ...options, shadow: false }} radius={0} style={{ position: 'absolute', inset: 0, opacity: options.barGlassStrength, borderWidth: top ? '0 0 1px' : '1px 0 0' }}>
            {options.barColour.startsWith('#') ? <span className="absolute inset-0" style={{ background: options.barColour, opacity: options.barColourStrength }} aria-hidden /> : null}
          </RealGlass>
        )}
        <Islands options={options} order={order} rendering={rendering} />
      </div>
      {!options.replaceTaskbar && !top && <WindowsTaskbar />}
    </div>
  );
}

export function DesktopPreview({ options, panels = true }: { options: WidgetOptions; panels?: boolean }) {
  const wallpaper = useWallpaper();
  const { rendering, failed } = useRendering(options);
  return (
    <div
      role="img"
      aria-label={`Preview of the desktop with the bar at the ${options.edge}`}
      aria-busy={!rendering && !failed}
      className={cn('relative w-full select-none overflow-hidden rounded-[16px] border border-[var(--glass-border)]', panels ? 'aspect-video' : 'aspect-[16/2.6]')}
      style={{ containerType: 'inline-size', background: 'var(--mesh)' }}
    >
      {(wallpaper.image || wallpaper.color) && (
        <div
          className="absolute inset-0 bg-cover bg-center"
          style={{ backgroundColor: wallpaper.color ?? undefined, backgroundImage: wallpaper.image ? `url("${wallpaper.image}")` : undefined }}
        />
      )}
      {rendering && <Desktop rendering={rendering} options={options} panels={panels} />}
      {failed && !rendering && (
        <p className="absolute inset-0 grid place-content-center justify-items-center gap-2 text-[12.5px] text-muted">
          <ImageOff size={18} aria-hidden />
          The preview can’t be shown. The widgets still work.
        </p>
      )}
    </div>
  );
}

function WindowsTaskbar() {
  return (
    <div className="flex items-center justify-center" style={{ height: u(44), gap: u(16), background: 'rgb(var(--widget-taskbar-rgb) / 0.9)' }}>
      {Array.from({ length: 6 }, (_, index) => (
        <span key={index} style={{ width: u(24), height: u(24), borderRadius: u(5), background: 'var(--widget-taskbar-icon)' }} />
      ))}
    </div>
  );
}
