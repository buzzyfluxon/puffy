import { RotateCcw } from 'lucide-react';
import { useRef, useState } from 'react';
import { WIDGET_DEFAULTS } from '../../lib/widgetDefaults';
import { useControlLevel } from '../../stores/controlLevel';
import { useUiStore } from '../../stores/uiStore';
import { useWidgetsStore } from '../../stores/widgetsStore';
import type { WidgetOptions } from '../../types/widgets';
import { routeFor } from '../app-shell/routes';
import { Button } from '../ui/Button';
import { Dialog } from '../ui/Dialog';
import { MINIMAL_KEYS } from './presets';
import { settingsOf, toDefaults } from './settings';
import type { OptionKey } from './settings';

const EVERY = Object.keys(WIDGET_DEFAULTS) as OptionKey[];
const count = (patch: Partial<WidgetOptions>) => {
  const changed = Object.keys(patch).length;
  return changed === 0 ? 'already as it comes' : `${changed} option${changed === 1 ? '' : 's'}`;
};

export function ResetButton({ options }: { options: WidgetOptions | null }) {
  const [asking, setAsking] = useState(false);
  const cancel = useRef<HTMLButtonElement>(null);
  const apply = useWidgetsStore((s) => s.apply);
  const view = useUiStore((s) => s.view);
  const minimal = useControlLevel((s) => s.level === 'minimal');
  if (!options) return null;
  const all = toDefaults(options, WIDGET_DEFAULTS, EVERY);
  const page = settingsOf(view);
  const part = page.length > 0
    ? { name: `the page ${routeFor(view).label}`, button: 'Reset this page', patch: toDefaults(options, WIDGET_DEFAULTS, page.flatMap(({ keys }) => keys)) }
    : minimal ? { name: 'Minimal control', button: 'Reset Minimal control', patch: toDefaults(options, WIDGET_DEFAULTS, MINIMAL_KEYS) } : null;
  const reset = (patch: Partial<WidgetOptions>) => {
    apply(patch);
    setAsking(false);
  };
  const none = Object.keys(all).length === 0;
  return (
    <>
      <Button variant="ghost" icon={RotateCcw} disabled={none} title={none ? 'Every option is as it comes.' : undefined} onClick={() => setAsking(true)}>Reset to default</Button>
      <Dialog
        open={asking}
        onClose={() => setAsking(false)}
        title="Reset to default?"
        initialFocusRef={cancel}
        description={
          <span className="flex flex-col gap-2">
            {part && <span>Only {part.name}: {count(part.patch)}.</span>}
            <span>Every option of the widgets: {count(all)}.</span>
            <span>Your town, calendars, name and lists of apps and screens stay. “Undo last change” takes it back until you close the app.</span>
          </span>
        }
        footer={
          <>
            <Button ref={cancel} variant="ghost" onClick={() => setAsking(false)}>Cancel</Button>
            {part && <Button variant="secondary" disabled={Object.keys(part.patch).length === 0} onClick={() => reset(part.patch)}>{part.button}</Button>}
            <Button variant="danger" onClick={() => reset(all)}>Reset everything</Button>
          </>
        }
      />
    </>
  );
}
