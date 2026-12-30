import { useState } from 'react';
import type { ReactNode } from 'react';
import { useWidgetsStore } from '../../stores/widgetsStore';
import type { WidgetOptions } from '../../types/widgets';
import { ConfirmDialog } from '../ui/ConfirmDialog';
import { islandInfo, toggleIsland } from './catalog';
import { barFit, smaller } from './fit';
import type { Fit } from './fit';
import { gathered } from './groups';

export function useIslandSwitch(options: WidgetOptions): { change: (id: string) => void; now: Fit; dialog: ReactNode } {
  const order = options.islands;
  const apply = useWidgetsStore((s) => s.apply);
  const tray = useWidgetsStore((s) => s.status?.trayIcons ?? 0);
  const [asking, setAsking] = useState<string | null>(null);
  const toggled = (id: string) => gathered(toggleIsland(order, id), options);
  const fit = (islands: string[]) => barFit(islands, tray, options, window.screen.width);
  const now = fit(order);
  const next = fit(asking ? toggled(asking) : order);
  const change = (id: string) => {
    const islands = toggled(id);
    const size = options.shrink ? now.size : 1;
    if (!order.includes(id) && (fit(islands).size < size || fit(islands).full)) setAsking(id);
    else apply({ islands });
  };
  const name = asking ? islandInfo(asking).label : '';
  const dialog = (
    <ConfirmDialog
      open={asking !== null}
      title={`No room for ${name}`}
      confirmLabel={next.full ? 'Turn on anyway' : 'Make everything smaller'}
      cancelLabel="Leave it off"
      onCancel={() => setAsking(null)}
      onConfirm={() => {
        if (asking) apply({ islands: toggled(asking), shrink: true });
        setAsking(null);
      }}
      body={
        next.full
          ? `The bar is full. Even at the smallest size there isn’t room for ${name} on this screen, so something at the end of the bar would be left out.`
          : `With ${name} the bar is wider than this screen. To fit it, everything on the bar and the panels that open from it get ${smaller(next.size)} smaller than normal. They grow back when you switch something off.`
      }
    />
  );
  return { change, now, dialog };
}
