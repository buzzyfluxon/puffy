import type { ReactNode } from 'react';
import { OverlayPlacement } from '../overlay/OverlayReadout';
import { KeyboardReadout } from './KeyboardReadout';
import { parts, type Part } from './parts';
import type { PressStore } from './press';
import type { Area, KeyboardSettings, VoiceState } from './types';

export function Placed({
  settings,
  letters,
  store,
  area,
  screen,
  wrap = (_, piece) => piece,
  voice,
}: {
  settings: KeyboardSettings;
  letters: Record<number, string>;
  store: PressStore;
  area: Area;
  screen: { width: number; height: number };
  wrap?: (part: Part, piece: ReactNode) => ReactNode;
  voice?: VoiceState;
}) {
  const room = { width: screen.width * area.width, height: screen.height * area.height };
  return (
    <div
      className="kb-area absolute"
      style={{ left: `${area.left * 100}%`, top: `${area.top * 100}%`, width: `${area.width * 100}%`, height: `${area.height * 100}%` }}
    >
      {parts(settings).map(({ part, x, y }) => (
        <OverlayPlacement key={part} settings={{ x, y }}>
          {wrap(part, <KeyboardReadout settings={settings} letters={letters} store={store} part={part} room={room} {...(voice === undefined ? {} : { voice })} />)}
        </OverlayPlacement>
      ))}
    </div>
  );
}
