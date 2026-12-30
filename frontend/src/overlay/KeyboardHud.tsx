import { useEffect, useState } from 'react';
import { WHOLE } from '../keyboard/monitors';
import { Placed } from '../keyboard/Placed';
import type { Area, KeyboardSettings } from '../keyboard/types';
import { usePresses } from '../keyboard/usePresses';
import { useVoice } from '../keyboard/useVoice';

function useWindowSize() {
  const [size, setSize] = useState({ width: window.innerWidth, height: window.innerHeight });
  useEffect(() => {
    const read = () => setSize({ width: window.innerWidth, height: window.innerHeight });
    read();
    window.addEventListener('resize', read);
    return () => window.removeEventListener('resize', read);
  }, []);
  return size;
}

export function KeyboardHud({ settings, letters, label, area = WHOLE }: { settings: KeyboardSettings; letters: Record<number, string>; label: string; area?: Area | undefined }) {
  const store = usePresses(label);
  const screen = useWindowSize();
  const voice = useVoice(settings.voiceDot);
  return <Placed settings={settings} letters={letters} store={store} area={area} screen={screen} voice={settings.voiceDot ? voice.state : 0} />;
}
