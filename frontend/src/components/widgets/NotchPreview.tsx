import { ImageOff } from 'lucide-react';
import { AnimatePresence, motion } from 'motion/react';
import { useState } from 'react';
import type { CSSProperties } from 'react';
import { cn } from '../../lib/cn';
import { springSoft } from '../../lib/motion';
import type { WidgetOptions } from '../../types/widgets';
import { u, useRendering } from './rendering';
import { useWallpaper } from './useWallpaper';

const FORMS: { view: string; small?: string; label: string; shows: string[] }[] = [
  { view: 'notch-two', small: 'notch-small-two', label: 'Two at once', shows: ['music', 'agents'] },
  { view: 'notch-four', small: 'notch-small-four', label: 'Four at once', shows: ['music', 'agents', 'timer', 'downloads'] },
  { view: 'notch-open-music', label: 'Music', shows: ['music'] },
  { view: 'notch-open-day', label: 'The day', shows: [] },
  { view: 'notch-call', label: 'A call', shows: ['calls'] },
  { view: 'notch-grown', label: 'A message', shows: ['messages'] },
  { view: 'notch-download', small: 'notch-small-download', label: 'A download', shows: ['downloads'] },
  { view: 'notch-battery', label: 'Headphones', shows: ['devices'] },
];
const WIDTH = 720;

const frosted = (radius: number) => ({
  backdropFilter: `blur(${u(16)}) saturate(1.3)`,
  clipPath: `inset(0 ${u(6)} 0 ${u(6)} round 0 0 ${u(radius)} ${u(radius)})`,
});

export function NotchPreview({ options }: { options: WidgetOptions }) {
  const wallpaper = useWallpaper();
  const { rendering, failed } = useRendering(options);
  const [chosen, setChosen] = useState(FORMS[0]!);
  const [grown, setGrown] = useState(false);
  const view = (options.notchSmall === 'icons' && !grown && chosen.small) || chosen.view;
  const name = options.notchLook === 'glass' ? `${view}:glass` : view;
  const layer = rendering?.layers[name];
  const missing = chosen.shows.some((id) => !options.notchShow.includes(id));
  return (
    <div className="flex flex-col gap-2.5">
      <div
        role="img" aria-label={`Preview of the motion island: ${chosen.label}`} aria-busy={!rendering && !failed}
        className="relative aspect-[16/8] w-full select-none overflow-hidden rounded-[16px] border border-[var(--glass-border)]"
        style={{ containerType: 'inline-size', background: 'var(--mesh)' }}
      >
        {(wallpaper.image || wallpaper.color) && (
          <div className="absolute inset-0 bg-cover bg-top" style={{ backgroundColor: wallpaper.color ?? undefined, backgroundImage: wallpaper.image ? `url("${wallpaper.image}")` : undefined }} />
        )}
        <div className={cn('absolute inset-x-0 top-0 flex justify-center transition-opacity', (!options.notchOn || missing) && 'opacity-45')} style={{ '--u': `${(options.notchSize * 100) / WIDTH}cqw` } as CSSProperties}>
          <AnimatePresence initial={false} mode="popLayout">
            {layer && (
              <motion.img
                key={name} src={rendering.images[layer.file]} alt="" draggable={false} transition={springSoft}
                initial={{ y: '-100%' }} animate={{ y: 0 }} exit={{ opacity: 0, y: '-60%' }} style={{ width: u(layer.at[2]), height: u(layer.at[3]), ...(options.notchLook === 'glass' && chosen.view !== 'notch-four' ? frosted(layer.radius) : {}) }}
              />
            )}
          </AnimatePresence>
        </div>
        {failed && !rendering && (
          <p className="absolute inset-0 grid place-content-center justify-items-center gap-2 text-[12.5px] text-muted">
            <ImageOff size={18} aria-hidden />
            The preview can’t be shown. The widgets still work.
          </p>
        )}
      </div>
      <div className="flex flex-wrap gap-1.5 px-1" role="group" aria-label="What to show in the preview">
        {FORMS.map((form) => (
          <button
            key={form.view} type="button" aria-pressed={form === chosen} onClick={() => setChosen(form)}
            className={cn('inline-flex h-7 items-center rounded-full border px-2.5 text-[12px] font-medium transition-colors', form === chosen ? 'border-[var(--accent)] text-text' : 'border-border text-muted hover:text-text')}
            style={{ background: form === chosen ? 'rgb(var(--accent-rgb) / 0.12)' : undefined }}
          >
            {form.label}
          </button>
        ))}
      </div>
      {options.notchSmall === 'icons' && chosen.small && (
        <button type="button" aria-pressed={grown} onClick={() => setGrown(!grown)} className="self-start px-2 text-[12px] font-medium text-accent hover:underline">
          {grown ? 'Back to icons only' : 'What it says when something is new'}
        </button>
      )}
      {(!options.notchOn || missing) && <p className="px-2 text-[11.5px] text-muted">{options.notchOn ? 'Something of this is switched off now.' : 'The island is off now.'}</p>}
    </div>
  );
}
