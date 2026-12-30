import { MoreHorizontal, Plus } from 'lucide-react';
import { useState } from 'react';
import { cn } from '../../lib/cn';
import type { Grade, Monitor, Preset } from '../../types/displayColor';
import { Button, IconButton } from '../ui/Button';
import { ConfirmDialog } from '../ui/ConfirmDialog';
import { ContextMenu } from '../ui/ContextMenu';
import { Dialog } from '../ui/Dialog';
import { GlassCard } from '../ui/GlassCard';
import { useContextMenu } from '../ui/menu';
import type { MenuEntry } from '../ui/menu';
import { PRESETS, sameGrade } from './grade';
import { monitorName } from './monitors';

function Chip({ name, what, active, onClick }: { name: string; what?: string; active: boolean; onClick: () => void }) {
  return (
    <button
      type="button" onClick={onClick} title={what} aria-pressed={active}
      className={cn('max-w-full truncate rounded-full border px-3.5 py-1.5 text-[12.5px] font-medium text-text transition-colors', active ? 'border-[var(--accent)] bg-[rgb(var(--accent-rgb)/0.1)]' : 'border-border hover:bg-[var(--hover)]')}
    >
      {name}
    </button>
  );
}

export function Presets({ grade, presets, monitors, keys, onApply, send }: {
  grade: Grade; presets: Preset[]; monitors: Monitor[];
  keys: string[];
  onApply: (keys: string[], grade: Grade) => void;
  send: (command: string, args?: Record<string, unknown>, failed?: (why: string) => void) => Promise<boolean>;
}) {
  const menu = useContextMenu();
  const [of, setOf] = useState<Preset | null>(null);
  const [naming, setNaming] = useState<{ from: string | null } | null>(null);
  const [name, setName] = useState('');
  const [problem, setProblem] = useState<string | null>(null);
  const [deleting, setDeleting] = useState<string | null>(null);

  const ask = (from: string | null) => {
    setName(from ?? '');
    setProblem(null);
    setNaming({ from });
  };
  const save = async () => {
    if (!naming || !name.trim()) return;
    setProblem(null);
    const done = naming.from === null
      ? await send('display_color_preset_save', { name, grade }, setProblem)
      : await send('display_color_preset_rename', { from: naming.from, to: name }, setProblem);
    if (done) setNaming(null);
  };
  const entries: MenuEntry[] = of
    ? [
        ...(monitors.length > 1
          ? [
              ...monitors.map((m): MenuEntry => ({ id: m.key, label: `Apply to display ${m.number}: ${monitorName(m)}`, onSelect: () => onApply([m.key], of.grade) })),
              { id: 'all', label: 'Apply to all monitors', onSelect: () => onApply(monitors.map((m) => m.key), of.grade) },
              { id: 'line', kind: 'separator' } as const,
            ]
          : []),
        { id: 'rename', label: 'Rename', onSelect: () => ask(of.name) },
        { id: 'delete', label: 'Delete', danger: true, onSelect: () => setDeleting(of.name) },
      ]
    : [];

  return (
    <GlassCard title="Presets" actions={<Button size="sm" icon={Plus} onClick={() => ask(null)}>Save as preset</Button>}>
      <div className="flex flex-wrap gap-2" role="group" aria-label="Presets of the app">
        {PRESETS.map((preset) => (
          <Chip key={preset.name} name={preset.name} what={preset.what} active={sameGrade(grade, preset.grade)} onClick={() => onApply(keys, preset.grade)} />
        ))}
      </div>
      {presets.length > 0 && (
        <>
          <p className="label-caps mb-2 mt-4">Your presets</p>
          <ul className="flex flex-wrap gap-2" aria-label="Your presets">
            {presets.map((preset) => (
              <li key={preset.name} className="flex max-w-full items-center gap-0.5">
                <Chip name={preset.name} active={sameGrade(grade, preset.grade)} onClick={() => onApply(keys, preset.grade)} />
                <IconButton
                  icon={MoreHorizontal} size={14} label={`Options for ${preset.name}`} aria-haspopup="menu"
                  onClick={(event) => {
                    setOf(preset);
                    const at = event.currentTarget.getBoundingClientRect();
                    menu.openAt({ x: at.left, y: at.bottom });
                  }}
                />
              </li>
            ))}
          </ul>
        </>
      )}
      <ContextMenu position={menu.position} entries={entries} onClose={menu.close} label={of ? `Preset ${of.name}` : 'Preset'} />
      <Dialog
        open={naming !== null}
        onClose={() => setNaming(null)}
        title={naming?.from == null ? 'Save as preset' : 'Rename preset'}
        width="sm"
        footer={
          <>
            <Button variant="ghost" onClick={() => setNaming(null)}>Cancel</Button>
            <Button variant="primary" onClick={() => void save()} disabled={!name.trim()}>Save</Button>
          </>
        }
      >
        <label className="flex flex-col gap-1.5 text-[12.5px] text-muted">
          Name
          <input
            className="field" value={name} maxLength={40}
            onChange={(event) => {
              setName(event.target.value);
              setProblem(null);
            }}
            onKeyDown={(event) => event.key === 'Enter' && void save()}
          />
        </label>
        {problem && <p role="alert" className="mt-2 text-[12px] text-bad">{problem}</p>}
        {naming?.from == null && presets.some((p) => p.name === name.trim()) && <p className="mt-2 text-[12px] text-muted">This replaces the preset of that name.</p>}
      </Dialog>
      <ConfirmDialog
        open={deleting !== null}
        title="Delete this preset?"
        body={`“${deleting ?? ''}” is removed from your presets. The colours on your screens stay as they are.`}
        confirmLabel="Delete preset"
        tone="danger"
        onCancel={() => setDeleting(null)}
        onConfirm={() => {
          if (deleting) void send('display_color_preset_delete', { name: deleting });
          setDeleting(null);
        }}
      />
    </GlassCard>
  );
}
