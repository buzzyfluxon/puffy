import { useLayoutEffect, useRef, useState } from 'react';
import { KeyboardReadout } from './KeyboardReadout';
import type { PressStore } from './press';
import type { KeyboardSettings } from './types';
import { useDemoVoice } from './useVoice';

export function KeyboardLive({ settings, letters, store }: { settings: KeyboardSettings; letters: Record<number, string>; store: PressStore }) {
  const box = useRef<HTMLDivElement>(null);
  const keys = useRef<HTMLDivElement>(null);
  const [scale, setScale] = useState(1);
  const [height, setHeight] = useState<number>();
  const voice = useDemoVoice(settings.voiceDot);

  useLayoutEffect(() => {
    const room = box.current;
    const drawn = keys.current;
    if (!room || !drawn || typeof ResizeObserver === 'undefined') return;
    const fit = () => {
      const next = Math.min(1, (room.clientWidth - 32) / Math.max(1, drawn.offsetWidth));
      setScale(next);
      setHeight(drawn.offsetHeight * next);
    };
    const observer = new ResizeObserver(fit);
    observer.observe(room);
    observer.observe(drawn);
    fit();
    return () => observer.disconnect();
  }, []);

  return (
    <div
      ref={box}
      className="flex min-h-[260px] w-full flex-col justify-center overflow-hidden rounded-[14px] border border-[var(--glass-border)] p-4"
      style={{ background: 'linear-gradient(135deg, rgb(var(--accent-rgb) / 0.18), rgb(0 0 0 / 0.55) 45%, rgb(0 0 0 / 0.75))' }}
    >
      <div className="flex w-full items-center justify-center" style={{ height }}>
        <div ref={keys} className="w-max shrink-0" style={{ transform: `scale(${scale})` }}>
          <KeyboardReadout settings={settings} letters={letters} store={store} voice={voice} />
        </div>
      </div>
    </div>
  );
}
