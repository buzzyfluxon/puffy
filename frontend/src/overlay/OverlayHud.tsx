import { getCurrentWindow } from '@tauri-apps/api/window';
import { useEffect, useState, type ReactNode } from 'react';
import { resolveMode, useSystemDark } from '../lib/appearance';
import { insideTauri, invoke } from '../lib/bridge';
import type { HudScreen } from '../keyboard/types';
import { useKeyboardSettings } from '../keyboard/useKeyboardSettings';
import { useScreenAnswer } from '../keyboard/useScreens';
import type { AppSettings } from '../types/models';
import { KeyboardHud } from './KeyboardHud';
import { OverlayPlacement, OverlayReadout } from './OverlayReadout';
import { useAway } from './useAway';
import { useLiveSnapshot } from './useLiveSnapshot';
import { useOverlaySettings } from './useOverlaySettings';

function Fading({ away, children }: { away: boolean; children: ReactNode }) {
  return (
    <div data-away={away} className="absolute inset-0 transition-opacity ease-out" style={{ opacity: away ? 0 : 1, transitionDuration: away ? '700ms' : '140ms' }}>
      {children}
    </div>
  );
}

export function OverlayHud() {
  const { settings } = useOverlaySettings();
  const snapshot = useLiveSnapshot();
  const keyboard = useKeyboardSettings(true);
  const label = insideTauri ? getCurrentWindow().label : 'overlay';
  const screen = useScreenAnswer<HudScreen>('overlay_screen');
  const [app, setApp] = useState<AppSettings | null>(null);
  const systemDark = useSystemDark();
  const away = useAway();

  useEffect(() => {
    invoke<AppSettings>('get_settings').then(setApp).catch(() => {});
  }, [settings, keyboard.settings?.enabled, keyboard.settings?.pressedColor]);
  useEffect(() => {
    if (!app) return;
    const root = document.documentElement;
    root.dataset.theme = app.theme;
    root.dataset.mode = resolveMode(app.mode, systemDark);
    root.dataset.motion = app.motionLevel;
  }, [app, systemDark]);

  return (
    <div className="fixed inset-0 overflow-hidden">
      {settings?.enabled && (screen?.stats ?? !insideTauri) && (
        <Fading away={away && settings.hideIdle}>
          <OverlayPlacement settings={settings}>
            <OverlayReadout settings={settings} snapshot={snapshot} />
          </OverlayPlacement>
        </Fading>
      )}
      {keyboard.settings?.enabled && (screen?.keys ?? !insideTauri) && (
        <Fading away={away && keyboard.settings.hideIdle}>
          <KeyboardHud settings={keyboard.settings} letters={keyboard.letters} label={label} area={screen?.area} />
        </Fading>
      )}
    </div>
  );
}
