import { memo, useMemo, type CSSProperties } from 'react';
import { arrange, mouseUnits } from './arrange';
import { KeyFace } from './KeyFace';
import { legend } from './keys';
import { PRESSED } from './looks';
import { layoutKeys, type PlacedKey } from './layout';
import { MouseDrawing } from './MouseDrawing';
import type { PressStore } from './press';
import { sizes } from './size';
import { useLit, useOn } from './usePresses';
import { VoiceDot } from './VoiceDot';
import type { KeyboardSettings, VoiceState } from './types';

const Key = memo(function Key({ placed, letters, symbols, store }: { placed: PlacedKey; letters: Record<number, string>; symbols: boolean; store: PressStore }) {
  const lit = useLit(store, placed.key.scan);
  const on = useOn(store, placed.key.scan);
  const long = !(symbols && placed.key.icon) && legend(placed.key, letters, symbols).length > 2;
  return (
    <div
      className="kb-cell"
      style={{
        left: `calc(var(--u) * ${placed.x})`,
        top: `calc(var(--u) * ${placed.y})`,
        width: `calc(var(--u) * ${placed.w})`,
        height: `calc(var(--u) * ${placed.h})`,
      }}
    >
      <div className="kb-key" data-key={placed.key.scan} data-down={lit} data-on={on} data-long={long}>
        <KeyFace def={placed.key} letters={letters} symbols={symbols} />
      </div>
    </div>
  );
});

export function KeyboardReadout({
  settings,
  letters,
  store,
  part = 'both',
  room,
  voice = 0,
}: {
  settings: KeyboardSettings;
  letters: Record<number, string>;
  store: PressStore;
  part?: 'both' | 'keys' | 'mouse';
  room?: { width: number; height: number } | undefined;
  voice?: VoiceState;
}) {
  const layout = useMemo(() => layoutKeys(settings.keys), [settings.keys]);
  const units = sizes(settings, layout, room);
  const keys = part !== 'mouse' && layout.keys.length > 0;
  const mouse = part !== 'keys' && settings.mouse;
  if (!keys && !mouse) return null;
  const places = arrange(settings, layout, units, part);
  const pressed = PRESSED[settings.pressedColor];
  const style = {
    '--u': `${keys ? units.key : units.mouse}px`,
    '--kb-a': settings.opacity / 100,
    '--kb-press': pressed.fill,
    '--kb-press-ink': pressed.ink,
    gap: places.gap,
    padding: `${places.padding}px ${places.padRight}px ${places.padding}px ${places.padLeft}px`,
  } as CSSProperties;
  return (
    <div className="kb-overlay" data-style={settings.style} data-mouse={settings.mouseSide} style={style}>
      {keys && (
        <div className="relative" style={{ width: units.key * layout.width, height: units.key * layout.height }}>
          {layout.keys.map((placed) => (
            <Key key={placed.key.scan} placed={placed} letters={letters} symbols={settings.legends === 'symbols'} store={store} />
          ))}
        </div>
      )}
      {mouse && <MouseDrawing height={units.mouse * mouseUnits(layout)} wheel={settings.wheel} sideButtons={settings.sideButtons} store={store} />}
      {places.dot && <VoiceDot state={voice} {...places.dot} />}
    </div>
  );
}
