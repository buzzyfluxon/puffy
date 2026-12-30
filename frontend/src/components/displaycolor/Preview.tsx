import { ChevronsLeftRight, Eye } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import type { Grade } from '../../types/displayColor';
import { Button } from '../ui/Button';
import { GlassCard } from '../ui/GlassCard';
import { SegmentedControl } from '../ui/SegmentedControl';
import { useWallpaper } from '../widgets/useWallpaper';
import { NEUTRAL, graded } from './grade';
import { paintTestPicture } from './testPicture';

const WIDTH = 640;
const HEIGHT = 360;

type Source = 'test' | 'wallpaper';

export function Preview({ grade, was, comparing, onCompare, canCompare }: {
  grade: Grade; was: { vibrance: number; hue: number }; comparing: boolean; onCompare: (held: boolean) => void; canCompare: boolean;
}) {
  const [source, setSource] = useState<Source>('test');
  const [split, setSplit] = useState(50);
  const [picture, setPicture] = useState<ImageData | null>(null);
  const before = useRef<HTMLCanvasElement>(null);
  const after = useRef<HTMLCanvasElement>(null);
  const { image } = useWallpaper();
  const wallpaper = source === 'wallpaper' && image !== null;

  useEffect(() => {
    const context = before.current?.getContext('2d', { willReadFrequently: true });
    if (!context) return;
    const read = () => setPicture(context.getImageData(0, 0, WIDTH, HEIGHT));
    if (!wallpaper) {
      paintTestPicture(context, WIDTH, HEIGHT);
      read();
      return;
    }
    let current = true;
    const loaded = new Image();
    loaded.onload = () => {
      if (!current) return;
      const scale = Math.max(WIDTH / loaded.width, HEIGHT / loaded.height);
      const [w, h] = [loaded.width * scale, loaded.height * scale];
      context.drawImage(loaded, (WIDTH - w) / 2, (HEIGHT - h) / 2, w, h);
      read();
    };
    loaded.src = image;
    return () => {
      current = false;
    };
  }, [wallpaper, image]);

  const { vibrance, hue } = was;
  useEffect(() => {
    const context = after.current?.getContext('2d');
    if (!context || !picture) return;
    const frame = requestAnimationFrame(() => context.putImageData(new ImageData(graded(picture.data, comparing ? NEUTRAL : grade, { vibrance, hue }), WIDTH, HEIGHT), 0, 0));
    return () => cancelAnimationFrame(frame);
  }, [picture, grade, vibrance, hue, comparing]);

  return (
    <GlassCard
      title="Preview"
      actions={
        image && (
          <SegmentedControl<Source> size="sm" label="Picture" value={source} onChange={setSource} options={[{ value: 'test', label: 'Test picture' }, { value: 'wallpaper', label: 'Wallpaper' }]} />
        )
      }
    >
      <div className="relative overflow-hidden rounded-[var(--r-md)] border border-border">
        <canvas ref={before} width={WIDTH} height={HEIGHT} className="block w-full" role="img" aria-label="Before the change" />
        <canvas ref={after} width={WIDTH} height={HEIGHT} className="absolute inset-0 h-full w-full" role="img" aria-label="With the change" style={{ clipPath: `inset(0 0 0 ${split}%)` }} />
        <input
          type="range" min={0} max={100} value={split} aria-label="Divide between before and after" onChange={(event) => setSplit(Number(event.target.value))}
          className="peer absolute inset-0 h-full w-full cursor-ew-resize opacity-0"
        />
        <span className="pointer-events-none absolute inset-y-0 w-[2px] -translate-x-1/2 bg-surface-2" style={{ left: `${split}%`, boxShadow: 'var(--elev-1)' }} aria-hidden />
        <span className="pointer-events-none absolute top-1/2 grid h-7 w-7 -translate-x-1/2 -translate-y-1/2 place-items-center rounded-full bg-surface-2 text-text peer-focus-visible:ring-2 peer-focus-visible:ring-[var(--accent)]" style={{ left: `${split}%`, boxShadow: 'var(--elev-1)' }} aria-hidden>
          <ChevronsLeftRight size={14} />
        </span>
        <span className="glass-raised pointer-events-none absolute left-2 top-2 rounded-full px-2 py-0.5 text-[11px] font-semibold text-text" aria-hidden>Before</span>
        <span className="glass-raised pointer-events-none absolute right-2 top-2 rounded-full px-2 py-0.5 text-[11px] font-semibold text-text" aria-hidden>After</span>
      </div>
      <div className="mt-3 flex flex-wrap items-center justify-between gap-3">
        <p className="min-w-[180px] flex-1 text-[11.5px] text-muted">
          A screen that is already graded shows both sides with its grade. Vibrance and hue are close, not exact.
        </p>
        <Button
          size="sm" icon={Eye} disabled={!canCompare} aria-label="Hold to compare" aria-pressed={comparing}
          onPointerDown={(event) => {
            event.currentTarget.setPointerCapture?.(event.pointerId);
            onCompare(true);
          }}
          onPointerUp={() => onCompare(false)}
          onPointerCancel={() => onCompare(false)}
          onBlur={() => onCompare(false)}
          onKeyDown={(event) => {
            if ((event.key === ' ' || event.key === 'Enter') && !event.repeat) onCompare(true);
          }}
          onKeyUp={(event) => {
            if (event.key === ' ' || event.key === 'Enter') onCompare(false);
          }}
        >
          Hold to compare
        </Button>
      </div>
    </GlassCard>
  );
}
