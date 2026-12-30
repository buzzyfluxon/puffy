import { Plus } from 'lucide-react';
import { useEffect, useState } from 'react';
import { Button } from '../components/ui/Button';
import { cn } from '../lib/cn';
import { ALL_KEYS, BOARD, KEY_BY_DOM, PRESETS } from './keys';
import { KeyFace } from './KeyFace';
import { neighbour, type Direction } from './layout';

const ARROWS: Record<string, Direction> = { ArrowLeft: 'left', ArrowRight: 'right', ArrowUp: 'up', ArrowDown: 'down' };

const same = (a: number[], b: number[]) => a.length === b.length && a.every((code) => b.includes(code));

export function KeyPicker({ keys, letters, symbols, onChange }: { keys: number[]; letters: Record<number, string>; symbols: boolean; onChange: (keys: number[]) => void }) {
  const [current, setCurrent] = useState(0x01);
  const [listening, setListening] = useState(false);
  const chosen = new Set(keys);

  useEffect(() => {
    if (!listening) return;
    const take = (event: KeyboardEvent) => {
      event.preventDefault();
      event.stopPropagation();
      const key = KEY_BY_DOM.get(event.code);
      if (!key) return;
      setListening(false);
      if (!keys.includes(key.scan)) onChange([...keys, key.scan]);
    };
    const stop = () => setListening(false);
    window.addEventListener('keydown', take, true);
    window.addEventListener('blur', stop);
    return () => {
      window.removeEventListener('keydown', take, true);
      window.removeEventListener('blur', stop);
    };
  }, [listening, keys, onChange]);

  const onKeyDown = (event: React.KeyboardEvent<HTMLDivElement>) => {
    const direction = ARROWS[event.key];
    if (!direction) return;
    event.preventDefault();
    const next = neighbour(current, direction);
    setCurrent(next);
    event.currentTarget.querySelector<HTMLElement>(`[data-scan="${next}"]`)?.focus();
  };

  return (
    <div className="flex flex-col gap-3">
      <div className="flex flex-wrap items-center gap-1.5">
        {PRESETS.map((preset) => {
          const active = same(preset.keys, keys);
          return (
            <button
              key={preset.name}
              type="button"
              aria-pressed={active}
              onClick={() => onChange(preset.keys)}
              className={cn(
                'rounded-full border px-3 py-1 text-[12px] font-medium transition-colors',
                active ? 'border-transparent bg-accent text-[var(--on-accent)]' : 'border-[var(--border)] text-muted hover:text-text',
              )}
            >
              {preset.name}
            </button>
          );
        })}
        <span className="ml-auto text-[12px] text-muted">
          {keys.length} {keys.length === 1 ? 'key' : 'keys'}
        </span>
        <Button variant="secondary" icon={Plus} onClick={() => setListening((on) => !on)} aria-pressed={listening}>
          {listening ? 'Cancel' : 'Press a key to add it'}
        </Button>
      </div>
      {listening && (
        <p role="status" className="text-[12.5px] text-accent">
          Press the key you want to add. This window only.
        </p>
      )}
      <div className="overflow-x-auto pb-1">
        <div className="kb-picker" role="group" aria-label="Keys to show" onKeyDown={onKeyDown} style={{ aspectRatio: `${BOARD.width} / ${BOARD.height}` }}>
          {ALL_KEYS.map((key) => {
            const on = chosen.has(key.scan);
            return (
              <button
                key={key.scan}
                type="button"
                data-scan={key.scan}
                tabIndex={key.scan === current ? 0 : -1}
                aria-pressed={on}
                aria-label={key.label.length === 1 && letters[key.scan] ? `${letters[key.scan]} (${key.name})` : key.name}
                title={key.name}
                onFocus={() => setCurrent(key.scan)}
                onClick={() => onChange(on ? keys.filter((code) => code !== key.scan) : [...keys, key.scan])}
                className="kb-pick"
                style={{
                  left: `${(key.x / BOARD.width) * 100}%`,
                  top: `${(key.y / BOARD.height) * 100}%`,
                  width: `${(key.w / BOARD.width) * 100}%`,
                  height: `${(key.h / BOARD.height) * 100}%`,
                }}
              >
                <span>
                  <KeyFace def={key} letters={letters} symbols={symbols} />
                </span>
              </button>
            );
          })}
        </div>
      </div>
    </div>
  );
}
