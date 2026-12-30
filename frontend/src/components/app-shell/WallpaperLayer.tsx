import { useEffect, useRef, useState } from 'react';
import { invoke, insideTauri } from '../../lib/bridge';

interface Wallpaper {
  image: string | null;
  color: string | null;
}

function measure(wallpaper: Wallpaper) {
  const root = document.documentElement.style;
  const apply = (lo: number, hi: number, busy: number) => {
    root.setProperty('--wall-lo', lo.toFixed(3));
    root.setProperty('--wall-hi', hi.toFixed(3));
    root.setProperty('--wall-busy', busy.toFixed(3));
  };
  if (wallpaper.image) {
    const img = new Image();
    img.onload = () => {
      const canvas = document.createElement('canvas');
      canvas.width = 48;
      canvas.height = 27;
      const ctx = canvas.getContext('2d', { willReadFrequently: true });
      if (!ctx) return;
      ctx.drawImage(img, 0, 0, canvas.width, canvas.height);
      const { data } = ctx.getImageData(0, 0, canvas.width, canvas.height);
      const values: number[] = [];
      for (let i = 0; i < data.length; i += 4) values.push((0.2126 * data[i]! + 0.7152 * data[i + 1]! + 0.0722 * data[i + 2]!) / 255);
      const mean = values.reduce((sum, value) => sum + value, 0) / values.length;
      const spread = Math.sqrt(values.reduce((sum, value) => sum + (value - mean) ** 2, 0) / values.length);
      const sorted = [...values].sort((x, y) => x - y);
      const at = (q: number) => sorted[Math.min(sorted.length - 1, Math.floor(q * sorted.length))] ?? mean;
      apply(at(0.01), at(0.99), spread);
    };
    img.src = wallpaper.image;
  } else if (wallpaper.color) {
    const [r = 0, g = 0, b = 0] = (wallpaper.color.match(/\d+/g) ?? []).map(Number);
    const luma = (0.2126 * r + 0.7152 * g + 0.0722 * b) / 255;
    apply(luma, luma, 0);
  }
}

export function WallpaperLayer({ active }: { active: boolean }) {
  const [wallpaper, setWallpaper] = useState<Wallpaper | null>(null);
  const layer = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!active || wallpaper || !insideTauri) return;
    invoke<Wallpaper>('window_wallpaper')
      .then((value) => {
        measure(value);
        setWallpaper(value);
      })
      .catch(() => setWallpaper({ image: null, color: null }));
  }, [active, wallpaper]);

  const ready = Boolean(wallpaper?.image || wallpaper?.color);
  useEffect(() => {
    if (!active || !insideTauri || !ready) return;
    let disposed = false;
    const cleanups: (() => void)[] = [];
    void import('@tauri-apps/api/window').then(async ({ currentMonitor, getCurrentWindow }) => {
      const win = getCurrentWindow();
      const place = async () => {
        const [position, monitor, scale] = await Promise.all([win.outerPosition(), currentMonitor(), win.scaleFactor()]);
        const el = layer.current;
        if (disposed || !el || !monitor) return;
        el.style.width = `${monitor.size.width / scale}px`;
        el.style.height = `${monitor.size.height / scale}px`;
        el.style.transform = `translate3d(${(monitor.position.x - position.x) / scale}px, ${(monitor.position.y - position.y) / scale}px, 0)`;
      };
      await place();
      const unMoved = await win.onMoved(() => void place());
      const unResized = await win.onResized(() => void place());
      const unScale = await win.onScaleChanged(() => void place());
      cleanups.push(unMoved, unResized, unScale);
      if (disposed) cleanups.forEach((fn) => fn());
    });
    return () => {
      disposed = true;
      cleanups.forEach((fn) => fn());
    };
  }, [active, ready]);

  if (!active || !wallpaper || (!wallpaper.image && !wallpaper.color)) return null;
  return (
    <div className="wallpaper-clip" aria-hidden>
      <div
        ref={layer}
        className="wallpaper-layer"
        style={{
          width: '100vw',
          height: '100vh',
          backgroundColor: wallpaper.color ?? undefined,
          backgroundImage: wallpaper.image ? `url("${wallpaper.image}")` : undefined,
        }}
      />
    </div>
  );
}
