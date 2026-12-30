import { Undo2 } from 'lucide-react';
import { useEffect, useState } from 'react';
import { invoke } from '../../lib/bridge';
import { messageOf } from '../../lib/errors';
import { useInsights } from '../../stores/insightsStore';
import { notify } from '../../stores/notificationStore';
import { Switch } from '../common/Switch';
import { Button } from '../ui/Button';

interface VisualEffect {
  id: string;
  label: string;
  description: string;
  enabled: boolean;
}

interface VisualEffectsState {
  mode: number;
  effects: VisualEffect[];
  restorable?: boolean;
}

const MODES = [
  { id: 0, label: 'Let Windows choose' },
  { id: 1, label: 'Best appearance' },
  { id: 2, label: 'Best performance' },
  { id: 3, label: 'Custom' },
];

export function VisualEffectsPage() {
  const [state, setState] = useState<VisualEffectsState | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const show = (next: VisualEffectsState) => {
    setState(next);
    setError(null);
    useInsights.getState().setVisualMode(next.mode);
  };

  useEffect(() => {
    invoke<VisualEffectsState>('visual_effects_get')
      .then(show)
      .catch((err) => setError(messageOf(err)));
  }, []);

  const change = async (command: string, args: Record<string, unknown>) => {
    setBusy(true);
    try {
      show(await invoke<VisualEffectsState>(command, args));
    } catch (err) {
      setError(messageOf(err));
      notify('high', 'Could not change visual effects', messageOf(err));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="flex max-w-3xl flex-col gap-4">
      <p className="text-[13px] text-muted">
        The live values from Windows&rsquo; <span className="code-chip">Performance Options</span>.
        The page reads the current system state on open, and every change is applied instantly.
      </p>
      {error && (
        <div role="alert" className="callout callout-bad text-[14px]">
          {error}
        </div>
      )}

      <section className="panel glass p-5" aria-label="Preset">
        <div className="mb-3 flex min-h-8 items-center justify-between gap-3">
          <p className="label-caps">Preset</p>
          {state?.restorable && (
            <Button size="sm" variant="secondary" icon={Undo2} disabled={busy} title="Everything on this page as it was before you first changed it here" onClick={() => void change('visual_effects_restore', {})}>
              Back to how it was
            </Button>
          )}
        </div>
        <div className="flex flex-wrap gap-2">
          {MODES.map((mode) => (
            <button
              key={mode.id}
              type="button"
              disabled={busy || state === null}
              aria-pressed={state?.mode === mode.id}
              onClick={() => void change('visual_effects_mode', { mode: mode.id })}
              className={`rounded-lg border px-3 py-1.5 text-[13px] transition-colors ${
                state?.mode === mode.id
                  ? 'glow-sm border-accent text-accent'
                  : 'border-border text-muted hover:text-text'
              }`}
            >
              {mode.label}
            </button>
          ))}
        </div>
      </section>

      <section className="panel glass flex flex-col p-2" aria-label="Visual effects">
        {state === null && <p className="p-3 text-[14px] text-muted">Reading system settings…</p>}
        {(state?.effects ?? []).map((effect) => (
          <div
            key={effect.id}
            className="flex items-center justify-between gap-4 rounded-lg px-3 py-2.5 transition-colors hover:bg-surface-2"
          >
            <div className="min-w-0">
              <p className="text-[13px]">{effect.label}</p>
              <p className="text-[11px] text-faint">{effect.description}</p>
            </div>
            <Switch
              checked={effect.enabled}
              label={effect.label}
              disabled={busy}
              onChange={() => void change('visual_effect_set', { id: effect.id, enabled: !effect.enabled })}
            />
          </div>
        ))}
      </section>
    </div>
  );
}
