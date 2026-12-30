import { Plus, X } from 'lucide-react';
import { AnimatePresence, motion } from 'motion/react';
import { cn } from '../../lib/cn';
import { springSoft } from '../../lib/motion';
import { useWidgetsStore } from '../../stores/widgetsStore';
import type { WidgetOptions } from '../../types/widgets';
import { Button, IconButton } from '../ui/Button';
import { islandInfo } from './catalog';
import { gathered, toggleSection } from './groups';

export function Combined({ options }: { options: WidgetOptions }) {
  const apply = useWidgetsStore((s) => s.apply);
  const { groups } = options;
  const islands = gathered(options.islands, options);
  const change = (next: string[][]) => apply({ groups: next, islands: gathered(islands, { ...options, groups: next }) });
  return (
    <div className="flex flex-col gap-4">
      <AnimatePresence initial={false}>
        {groups.map((group, index) => {
          const shown = group.filter((id) => islands.includes(id));
          return (
            <motion.div key={index} layout transition={springSoft} initial={{ opacity: 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0 }}>
              <div className="mb-2 flex items-center gap-2">
                <p className="text-[12.5px] font-semibold text-text">Pill {index + 1}</p>
                <p className="flex-1 text-[11.5px] text-muted">
                  {shown.length > 1 ? `${shown.length} widgets` : 'Choose at least two'}
                </p>
                {groups.length > 1 && <IconButton icon={X} size={13} label={`Take pill ${index + 1} apart`} onClick={() => change(groups.filter((_, k) => k !== index))} />}
              </div>
              <div className="flex flex-wrap gap-2" role="group" aria-label={`Widgets in pill ${index + 1}`}>
                {islands.map((id) => {
                  const { icon: Icon, label } = islandInfo(id);
                  const on = group.includes(id);
                  return (
                    <button
                      key={id} type="button" aria-pressed={on} onClick={() => change(toggleSection(groups, index, id))}
                      className={cn(
                        'flex items-center gap-1.5 rounded-full border px-3 py-1.5 text-[12px] font-medium transition-colors',
                        on ? 'border-accent bg-accent text-on-accent' : 'border-border text-muted hover:text-text',
                      )}
                    >
                      <Icon size={13} aria-hidden />
                      {label}
                    </button>
                  );
                })}
              </div>
            </motion.div>
          );
        })}
      </AnimatePresence>
      <div>
        <Button size="sm" variant="secondary" icon={Plus} disabled={groups.length >= 4 || groups.some((group) => group.length === 0)} onClick={() => change([...groups, []])}>
          Another pill
        </Button>
      </div>
    </div>
  );
}
