import { Keyboard, X } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import { invoke } from '../lib/bridge';
import { cn } from '../lib/cn';
import { comboFromEvent, prettyHotkey } from './keys';

export function ShortcutRecorder({
  hotkey,
  error,
  onRecord,
  onSave,
}: {
  hotkey: string;
  error: string | null;
  onRecord: () => void;
  onSave: (hotkey: string) => Promise<void>;
}) {
  const [recording, setRecording] = useState(false);
  const [held, setHeld] = useState('');
  const save = useRef(onSave);
  save.current = onSave;
  const queue = useRef<Promise<unknown>>(Promise.resolve());

  useEffect(() => {
    if (!recording) return;
    const then = (step: () => Promise<unknown>) => {
      queue.current = queue.current.then(step).catch(() => {});
    };
    then(() => invoke('overlay_capture', { active: true }));
    const onKeyDown = (event: KeyboardEvent) => {
      event.preventDefault();
      event.stopPropagation();
      if (event.code === 'Escape' && !event.ctrlKey && !event.altKey && !event.shiftKey) {
        setRecording(false);
        return;
      }
      const mods = [event.ctrlKey && 'Ctrl', event.altKey && 'Alt', event.shiftKey && 'Shift', event.metaKey && 'Win'].filter(Boolean).join(' + ');
      setHeld(mods);
      const combo = comboFromEvent(event);
      if (!combo) return;
      setRecording(false);
      then(() => save.current(combo));
    };
    const onKeyUp = (event: KeyboardEvent) => {
      event.preventDefault();
      setHeld('');
    };
    window.addEventListener('keydown', onKeyDown, true);
    window.addEventListener('keyup', onKeyUp, true);
    return () => {
      window.removeEventListener('keydown', onKeyDown, true);
      window.removeEventListener('keyup', onKeyUp, true);
      setHeld('');
      then(() => invoke('overlay_capture', { active: false }));
    };
  }, [recording]);

  return (
    <div className="flex flex-col gap-2">
      <div className="flex items-center gap-2">
        <div
          className={cn(
            'flex h-10 min-w-0 flex-1 items-center gap-2 rounded-[10px] border px-3 font-mono text-[13px]',
            recording ? 'border-[rgb(var(--accent-rgb)/0.7)] text-accent' : 'border-[var(--border)] text-text',
          )}
          style={{ background: recording ? 'rgb(var(--accent-rgb) / 0.1)' : 'var(--surface-sunken)' }}
          aria-live="polite"
        >
          <Keyboard size={15} className="shrink-0 opacity-70" aria-hidden />
          <span className="truncate">{recording ? held || 'Press the new shortcut…' : prettyHotkey(hotkey)}</span>
          {recording && <span className="ml-auto h-2 w-2 shrink-0 animate-pulse rounded-full bg-accent" aria-hidden />}
        </div>
        {recording ? (
          <button type="button" onClick={() => setRecording(false)} className="icon-btn" aria-label="Cancel recording">
            <X size={16} aria-hidden />
          </button>
        ) : (
          <button
            type="button"
            onClick={() => {
              onRecord();
              setRecording(true);
            }}
            className="rounded-[10px] bg-accent px-3 py-2 text-[12.5px] font-semibold text-[var(--on-accent)]"
          >
            Record
          </button>
        )}
      </div>
      <p className={cn('text-[11.5px]', error ? 'text-bad' : 'text-muted')} role={error ? 'alert' : undefined}>
        {error ?? (recording ? 'Hold Ctrl, Alt or Shift and press a key. Esc cancels.' : 'Press Record, then the keys you want. Works everywhere, even in games.')}
      </p>
    </div>
  );
}
