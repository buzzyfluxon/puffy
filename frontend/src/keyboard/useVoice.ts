import { useEffect, useState } from 'react';
import { invoke } from '../lib/bridge';
import { onBackendEvent } from '../lib/events';
import { KEYBOARD_VOICE_EVENT, type Voice, type VoiceState } from './types';

export function useVoice(refresh?: unknown): Voice {
  const [voice, setVoice] = useState<Voice>({ state: 0, widgets: true });
  useEffect(() => {
    let unlisten: (() => void) | undefined;
    let disposed = false;
    const ask = () =>
      void invoke<Voice>('keyboard_voice')
        .then((found) => !disposed && found && setVoice(found))
        .catch(() => {});
    void onBackendEvent<VoiceState>(KEYBOARD_VOICE_EVENT, (state) => setVoice({ state, widgets: true })).then((fn) => {
      if (disposed) return fn();
      unlisten = fn;
      ask();
    });
    window.addEventListener('focus', ask);
    return () => {
      disposed = true;
      unlisten?.();
      window.removeEventListener('focus', ask);
    };
  }, [refresh]);
  return voice;
}

export function useDemoVoice(on: boolean): VoiceState {
  const [talking, setTalking] = useState(true);
  useEffect(() => {
    if (!on || document.documentElement.dataset.motion === 'off') return;
    const timer = window.setInterval(() => setTalking((now) => !now), 1400);
    return () => window.clearInterval(timer);
  }, [on]);
  return on ? (talking ? 2 : 1) : 0;
}
