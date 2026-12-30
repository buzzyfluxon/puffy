import { Monitor } from 'lucide-react';
import { useEffect, useRef, useState, type ReactNode } from 'react';
import { parts, type Part } from './parts';
import { Placed } from './Placed';
import type { PressStore } from './press';
import type { Area, KeyboardSettings } from './types';
import { useDemoVoice } from './useVoice';

const clamp = (value: number) => Math.round(Math.min(100, Math.max(0, value)));

const place = (part: Part, x: number, y: number): Partial<KeyboardSettings> => (part === 'mouse' ? { mouseX: x, mouseY: y } : { x, y });

function Draggable({
  name,
  x,
  y,
  children,
  onDrag,
  onDrop,
  onStep,
}: {
  name: string;
  x: number;
  y: number;
  children: ReactNode;
  onDrag: (x: number, y: number) => void;
  onDrop: () => void;
  onStep: (x: number, y: number) => void;
}) {
  const hold = useRef<{ dx: number; dy: number } | null>(null);
  const move = (event: React.PointerEvent<HTMLElement>) => {
    const room = event.currentTarget.closest('.kb-area')?.getBoundingClientRect();
    if (!hold.current || !room) return;
    const rect = event.currentTarget.getBoundingClientRect();
    const free = { x: room.width - rect.width, y: room.height - rect.height };
    onDrag(
      free.x > 0 ? clamp(((event.clientX - room.left - hold.current.dx) / free.x) * 100) : x,
      free.y > 0 ? clamp(((event.clientY - room.top - hold.current.dy) / free.y) * 100) : y,
    );
  };
  const drop = () => {
    if (!hold.current) return;
    hold.current = null;
    onDrop();
  };
  return (
    <div
      tabIndex={0}
      role="group"
      aria-label={`${name}, ${x}% across and ${y}% down. Drag, or use the arrow keys to move.`}
      className="cursor-grab touch-none rounded-[8px] active:cursor-grabbing"
      onPointerDown={(event) => {
        const rect = event.currentTarget.getBoundingClientRect();
        event.currentTarget.setPointerCapture(event.pointerId);
        hold.current = { dx: event.clientX - rect.left, dy: event.clientY - rect.top };
      }}
      onPointerMove={move}
      onPointerUp={drop}
      onPointerCancel={drop}
      onKeyDown={(event) => {
        const step = event.shiftKey ? 10 : 1;
        const by: Record<string, [number, number]> = { ArrowLeft: [-step, 0], ArrowRight: [step, 0], ArrowUp: [0, -step], ArrowDown: [0, step] };
        const delta = by[event.key];
        if (!delta) return;
        event.preventDefault();
        onStep(clamp(x + delta[0]), clamp(y + delta[1]));
      }}
    >
      {children}
    </div>
  );
}

export function KeyboardPreview({
  settings,
  letters,
  store,
  screen,
  area,
  onSlide,
  onCommit,
  onMove,
}: {
  settings: KeyboardSettings;
  letters: Record<number, string>;
  store: PressStore;
  screen: { width: number; height: number };
  area: Area;
  onSlide: (patch: Partial<KeyboardSettings>) => void;
  onCommit: () => void;
  onMove: (patch: Partial<KeyboardSettings>) => void;
}) {
  const box = useRef<HTMLDivElement>(null);
  const [width, setWidth] = useState(640);
  const scale = width / screen.width;
  const voice = useDemoVoice(settings.voiceDot);

  useEffect(() => {
    const element = box.current;
    if (!element || typeof ResizeObserver === 'undefined') return;
    const observer = new ResizeObserver(() => setWidth(element.clientWidth || 640));
    observer.observe(element);
    return () => observer.disconnect();
  }, []);

  const spots = parts(settings);
  return (
    <div
      ref={box}
      className="relative w-full overflow-hidden rounded-[14px] border border-[var(--glass-border)]"
      style={{ aspectRatio: `${screen.width} / ${screen.height}`, background: 'linear-gradient(135deg, rgb(var(--accent-rgb) / 0.18), rgb(0 0 0 / 0.55) 45%, rgb(0 0 0 / 0.75))' }}
    >
      <Monitor size={56} strokeWidth={1} className="absolute left-1/2 top-1/2 -translate-x-1/2 -translate-y-1/2 text-[var(--hud-white)] opacity-10" aria-hidden />
      {area.height < 1 && (
        <div className="absolute inset-x-0 bg-[rgb(255_255_255/0.14)]" style={{ height: `${(1 - area.height) * 100}%`, ...(area.top > 0 ? { top: 0 } : { bottom: 0 }) }} aria-hidden />
      )}
      <div className="absolute left-0 top-0 origin-top-left" style={{ width: screen.width, height: screen.height, transform: `scale(${scale})` }}>
        <Placed
          settings={settings}
          letters={letters}
          store={store}
          area={area}
          screen={screen}
          voice={voice}
          wrap={(part, piece) => {
            const spot = spots.find((item) => item.part === part)!;
            return (
              <Draggable
                name={part === 'mouse' ? 'Mouse on the screen' : 'Keys on the screen'}
                x={spot.x}
                y={spot.y}
                onDrag={(x, y) => onSlide(place(part, x, y))}
                onDrop={onCommit}
                onStep={(x, y) => onMove(place(part, x, y))}
              >
                {piece}
              </Draggable>
            );
          }}
        />
      </div>
    </div>
  );
}
