import { Keyboard } from 'lucide-react';
import { useCallback, useEffect, type ReactNode } from 'react';
import { KeyPicker } from '../../keyboard/KeyPicker';
import { KeyboardLive } from '../../keyboard/KeyboardLive';
import { KeyboardPreview } from '../../keyboard/KeyboardPreview';
import { PRESSED } from '../../keyboard/looks';
import { areaOf, pixelsOf, targets, WHOLE } from '../../keyboard/monitors';
import { ScreensPicker } from '../../keyboard/ScreensPicker';
import { SIZE_MAX, SIZE_MIN } from '../../keyboard/size';
import type { KeyboardMonitor, KeyboardSettings, PressedColor } from '../../keyboard/types';
import { useKeyboardSettings } from '../../keyboard/useKeyboardSettings';
import { usePresses } from '../../keyboard/usePresses';
import { useScreenAnswer } from '../../keyboard/useScreens';
import { IdleSwitch } from '../../overlay/IdleSwitch';
import { VoiceSwitch } from '../../keyboard/VoiceSwitch';
import { invoke } from '../../lib/bridge';
import { cn } from '../../lib/cn';
import { WATCHED_EVENT, onBackendEvent } from '../../lib/events';
import { Skeleton } from '../ui/Display';
import { GlassCard } from '../ui/GlassCard';
import { SegmentedControl } from '../ui/SegmentedControl';
import { Slider } from '../ui/Slider';
import { Switch } from '../ui/Switch';

const COLOURS: { value: PressedColor; label: string }[] = [
  { value: 'accent', label: 'Accent' },
  { value: 'white', label: 'White' },
  { value: 'green', label: 'Green' },
  { value: 'cyan', label: 'Cyan' },
  { value: 'yellow', label: 'Yellow' },
];

const POSITIONS: { label: string; x: number; y: number }[] = [
  { label: 'Top left', x: 2, y: 4 },
  { label: 'Top center', x: 50, y: 4 },
  { label: 'Top right', x: 98, y: 4 },
  { label: 'Bottom left', x: 2, y: 96 },
  { label: 'Bottom center', x: 50, y: 96 },
  { label: 'Bottom right', x: 98, y: 96 },
];

function Row({ label, hint, children }: { label: string; hint?: string | undefined; children: ReactNode }) {
  return (
    <div className="flex flex-wrap items-center justify-between gap-3">
      <span className="text-[12.5px] text-muted">
        {label}
        {hint && <span className="block text-[11px] text-faint">{hint}</span>}
      </span>
      {children}
    </div>
  );
}

function Spots({ x, y, onPick }: { x: number; y: number; onPick: (x: number, y: number) => void }) {
  return (
    <div className="grid grid-cols-3 gap-1.5">
      {POSITIONS.map((spot) => {
        const active = x === spot.x && y === spot.y;
        return (
          <button
            key={spot.label}
            type="button"
            aria-pressed={active}
            onClick={() => onPick(spot.x, spot.y)}
            className={cn(
              'rounded-full border px-2 py-1 text-[11.5px] font-medium transition-colors',
              active ? 'border-transparent bg-accent text-[var(--on-accent)]' : 'border-[var(--border)] text-muted hover:text-text',
            )}
          >
            {spot.label}
          </button>
        );
      })}
    </div>
  );
}

function useWatching() {
  useEffect(() => {
    const watch = (active: boolean) => void invoke('keyboard_watch', { active }).catch(() => {});
    watch(true);
    let unlisten: (() => void) | undefined;
    let disposed = false;
    void onBackendEvent<boolean>(WATCHED_EVENT, watch).then((fn) => {
      if (disposed) fn();
      else unlisten = fn;
    });
    return () => {
      disposed = true;
      unlisten?.();
      watch(false);
    };
  }, []);
}

export function KeyboardPage() {
  const { settings, letters, update, preview, commit, error } = useKeyboardSettings();
  const store = usePresses('main');
  useWatching();
  const monitors = useScreenAnswer<KeyboardMonitor[]>('keyboard_monitors', settings?.enabled) ?? [];
  const setKeys = useCallback((keys: number[]) => void update({ keys }), [update]);

  if (!settings) {
    return (
      <GlassCard>
        <Skeleton className="h-40 w-full" />
      </GlassCard>
    );
  }
  const set = (patch: Partial<KeyboardSettings>) => void update(patch);
  const on = targets(settings.monitors, monitors);
  const shownOn = monitors.find((monitor) => on.includes(monitor.key));
  const screen = shownOn ? pixelsOf(shownOn) : { width: window.screen.width || 1920, height: window.screen.height || 1080 };
  const apart = settings.separate && settings.mouse;
  const slider = (label: string, key: 'size' | 'mouseSize' | 'x' | 'y' | 'mouseX' | 'mouseY' | 'opacity') => {
    const size = key === 'size' || key === 'mouseSize';
    return (
      <Slider
        label={label}
        value={settings[key]}
        min={size ? SIZE_MIN : 0}
        max={size ? SIZE_MAX : 100}
        suffix={size ? '%' : ''}
        onSlide={(value) => preview({ [key]: value })}
        onCommit={commit}
      />
    );
  };
  const switchRow = (label: string, key: 'mouse' | 'sideButtons' | 'wheel', hint?: string) => (
    <Row label={label} hint={hint}>
      <Switch label={label} checked={settings[key]} disabled={key !== 'mouse' && !settings.mouse} onChange={() => set({ [key]: !settings[key] })} />
    </Row>
  );

  return (
    <div className="grid grid-cols-1 gap-4 xl:grid-cols-12">
      {error && (
        <p className="callout callout-bad text-[12.5px] text-text xl:col-span-12" role="alert">
          {error}
        </p>
      )}
      <GlassCard className="xl:col-span-12">
        <div className="flex flex-wrap items-center gap-4">
          <span className="grid h-11 w-11 place-items-center rounded-[14px] text-accent" style={{ background: 'rgb(var(--accent-rgb) / 0.14)' }}>
            <Keyboard size={20} aria-hidden />
          </span>
          <div className="min-w-0 flex-1">
            <h2 className="font-display text-[18px] font-semibold tracking-tight text-text">{settings.enabled ? 'The keys are on the screen' : 'The keys are off'}</h2>
            <p className="text-[12.5px] text-muted">Your keys and mouse on top of games and apps, lighting up as you press them.</p>
          </div>
          <Switch label="Show the keys on the screen" checked={settings.enabled} onChange={() => set({ enabled: !settings.enabled })} />
        </div>
        <p className="callout mt-4 text-[12.5px] text-text">
          Anyone who can see your screen or stream sees the keys you press here. Switch it off before you type a password. Nothing you press is saved or sent anywhere.
        </p>
      </GlassCard>

      <GlassCard title="Your keys" subtitle="Press some to try them." className="xl:col-span-7">
        <KeyboardLive settings={settings} letters={letters} store={store} />
      </GlassCard>
      <GlassCard title="Style" className="xl:col-span-5">
        <div className="flex flex-col gap-3">
          <VoiceSwitch checked={settings.voiceDot} onChange={(voiceDot) => set({ voiceDot })} />
          <IdleSwitch what="keys" checked={settings.hideIdle} onChange={(hideIdle) => set({ hideIdle })} />
          <Row label="Look">
            <SegmentedControl
              label="Look"
              size="sm"
              value={settings.style}
              onChange={(style) => set({ style })}
              options={[
                { value: 'glass', label: 'Glass' },
                { value: 'outline', label: 'Outline' },
              ]}
            />
          </Row>
          {slider('Glass', 'opacity')}
          <Row label="Pressed key">
            <div className="flex gap-1.5">
              {COLOURS.map((colour) => (
                <button
                  key={colour.value}
                  type="button"
                  title={colour.label}
                  aria-label={`Pressed key colour ${colour.label}`}
                  aria-pressed={settings.pressedColor === colour.value}
                  onClick={() => set({ pressedColor: colour.value })}
                  className={cn('grid h-7 w-7 place-items-center rounded-full border-2 transition-transform', settings.pressedColor === colour.value ? 'scale-110 border-[var(--accent)]' : 'border-transparent')}
                >
                  <span className="h-4 w-4 rounded-full ring-1 ring-black/20" style={{ background: PRESSED[colour.value].fill }} />
                </button>
              ))}
            </div>
          </Row>
          <Row label="Shift, Tab and so on">
            <SegmentedControl
              label="Shift, Tab and so on"
              size="sm"
              value={settings.legends}
              onChange={(legends) => set({ legends })}
              options={[
                { value: 'symbols', label: 'Symbols' },
                { value: 'names', label: 'Names' },
              ]}
            />
          </Row>
        </div>
      </GlassCard>

      <GlassCard title="Keys" subtitle="Click a key to add or remove it." className="xl:col-span-12">
        <KeyPicker keys={settings.keys} letters={letters} symbols={settings.legends === 'symbols'} onChange={setKeys} />
      </GlassCard>

      <GlassCard title="Where they are" subtitle={`${shownOn ? `Display ${shownOn.number}` : 'Your screen'}. Drag them, or use the arrow keys.`} className="xl:col-span-7">
        <div className="mx-auto w-full max-w-[720px]">
          <KeyboardPreview
            settings={settings}
            letters={letters}
            store={store}
            screen={screen}
            area={shownOn ? areaOf(shownOn) : WHOLE}
            onSlide={preview}
            onCommit={commit}
            onMove={set}
          />
        </div>
      </GlassCard>
      <GlassCard title="Size and position" subtitle="X goes from left to right, Y from top to bottom." className="xl:col-span-5">
        <div className="flex flex-col gap-3">
          {settings.mouse && (
            <Row label="Same size for both" hint="Keys and mouse">
              <Switch
                label="Same size for both"
                checked={settings.sameSize}
                onChange={() => set(settings.sameSize ? { sameSize: false, mouseSize: settings.size } : { sameSize: true })}
              />
            </Row>
          )}
          {slider(settings.sameSize || !settings.mouse ? 'Size' : 'Key size', 'size')}
          {settings.mouse && !settings.sameSize && slider('Mouse size', 'mouseSize')}
          <hr className="border-[var(--border)]" />
          {apart && <span className="text-[12px] font-semibold text-text">Keys</span>}
          <Spots x={settings.x} y={settings.y} onPick={(x, y) => set({ x, y })} />
          {slider(apart ? 'Keys X' : 'X', 'x')}
          {slider(apart ? 'Keys Y' : 'Y', 'y')}
          {apart && (
            <>
              <hr className="border-[var(--border)]" />
              <span className="text-[12px] font-semibold text-text">Mouse</span>
              <Spots x={settings.mouseX} y={settings.mouseY} onPick={(mouseX, mouseY) => set({ mouseX, mouseY })} />
              {slider('Mouse X', 'mouseX')}
              {slider('Mouse Y', 'mouseY')}
            </>
          )}
        </div>
      </GlassCard>

      <GlassCard title="Monitors" subtitle="Click the ones that show the keys." className="xl:col-span-7">
        <ScreensPicker
          what="keys"
          monitors={monitors}
          chosen={settings.monitors}
          follow={settings.followMouse}
          onChange={(chosen) => set({ monitors: chosen })}
          onFollow={(followMouse) => set({ followMouse })}
        />
      </GlassCard>
      <GlassCard title="Mouse" className="xl:col-span-5">
        <div className="flex flex-col gap-3">
          {switchRow('Show the mouse', 'mouse')}
          {switchRow('Side buttons', 'sideButtons', 'Mouse buttons 4 and 5')}
          {switchRow('Wheel', 'wheel', 'Press, scroll up and down')}
          <Row label="Move them separately" hint="The mouse gets its own place">
            <Switch label="Move them separately" checked={settings.separate} disabled={!settings.mouse} onChange={() => set({ separate: !settings.separate })} />
          </Row>
          {settings.mouse && !settings.separate && (
            <Row label="Mouse stands">
              <SegmentedControl
                label="Mouse stands"
                size="sm"
                value={settings.mouseSide}
                onChange={(mouseSide) => set({ mouseSide })}
                options={[
                  { value: 'left', label: 'Left' },
                  { value: 'right', label: 'Right' },
                ]}
              />
            </Row>
          )}
        </div>
      </GlassCard>

      <p className="px-1 text-[11.5px] text-muted xl:col-span-12">
        Exclusive fullscreen games draw over everything, including this. Windows shows no keys on the lock screen or on administrator (UAC) prompts. Keys typed into programs run as administrator are only seen if this app
        runs as administrator, too.
      </p>
    </div>
  );
}
