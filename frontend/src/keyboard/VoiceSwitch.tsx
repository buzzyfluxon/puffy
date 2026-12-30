import { Switch } from '../components/ui/Switch';
import { useVoice } from './useVoice';

export function VoiceSwitch({ checked, onChange }: { checked: boolean; onChange: (checked: boolean) => void }) {
  const { widgets } = useVoice(checked);
  return (
    <div className="flex items-center justify-between gap-3">
      <span className="min-w-0 text-[12.5px] text-muted">
        Voice dot
        <span className="block text-[11px] text-faint">Shows whether your microphone is on in a Discord, Teams or TeamSpeak call. Needs the widgets.</span>
        {!widgets && <span className="block text-[11px] text-warn">The widgets are not running, so no dot will show.</span>}
      </span>
      <Switch label="Voice dot" checked={checked} onChange={() => onChange(!checked)} />
    </div>
  );
}
