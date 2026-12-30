import type { ViewId } from '../../types/models';
import type { WidgetOptions } from '../../types/widgets';
import { ACTIVITIES, GLASS_APPS, ISLANDS, PANELS } from './catalog';

const listed = (parts: (string | false)[]) => parts.filter(Boolean).join(', ');
const some = (count: number, one: string) => `${count} ${one}${count === 1 ? '' : 's'}`;

export function summaryOf(view: ViewId, options: WidgetOptions): string {
  switch (view) {
    case 'widgetBar':
      return listed([options.edge === 'top' ? 'At the top' : 'At the bottom', some(options.islands.length, 'widget'), options.hide === 'always' ? 'hides by itself' : options.hide === 'covered' && 'hides when covered']);
    case 'widgetLook':
      return listed([
        { auto: 'Like Windows', dark: 'Dark', light: 'Light' }[options.theme],
        { live: 'live glass', wallpaper: 'wallpaper glass', solid: 'no glass' }[options.glass],
        options.accent === '' ? 'colour of the wallpaper' : options.accent === 'windows' ? 'colour of Windows' : 'own colour',
      ]);
    case 'widgetWindows': {
      if (options.glass === 'solid') return 'Off, because the widgets have no glass';
      const on = GLASS_APPS.filter(({ id }) => options.glassApps.includes(id));
      if (on.length === 0) return options.glassAlso.length > 0 ? `Only ${some(options.glassAlso.length, 'app')}` : 'Off';
      if (options.glassApps.includes('others')) return options.glassExcept.length > 0 ? `All apps except ${options.glassExcept.length}` : 'All apps';
      return on.length <= 2 ? on.map(({ label }) => label).join(' and ') : `${on[0]!.label} and ${on.length - 1} more`;
    }
    case 'widgetDesktop': {
      const cards = (lock: boolean) => options.desktopItems.filter((item) => item.lock === lock).length;
      const alt = options.altTab && { grid: false, flip: 'Flip 3D', cover: 'Cover flow' }[options.switcherStyle];
      if (!options.desktopOn && !options.lockOn) return alt ? `No cards, ${alt} for Alt + Tab` : 'No cards';
      return listed([options.desktopOn && `${some(cards(false), 'card')} on the desktop`, options.lockOn && `${some(cards(true), 'card')} on the lock screen`, alt && `${alt} for Alt + Tab`]);
    }
    case 'widgetNotch':
      if (!options.notchOn) return 'Off';
      return `${options.notchShow.length} of ${ACTIVITIES.length} kinds of news, ${{ main: 'on the main screen', active: 'on the screen in use', every: 'on every screen' }[options.notchScreens]}${{ running: '', always: ', always there', news: `, for ${options.notchSeconds} seconds` }[options.notchWhen]}`;
    case 'widgetPanels':
      return `${PANELS.filter(({ key }) => options[key]).length} of ${PANELS.length} parts in the home panel`;
    case 'widgetAlerts':
      return options.doNotDisturb ? 'Quiet: they wait in the home panel' : options.notchOn && options.notchShow.includes('messages') ? 'In the motion island' : options.noteIsland ? 'At the top of the screen' : options.alertsInPill ? `In the pill, for ${options.alertSeconds} seconds` : 'Only in the home panel';
    case 'widgetKeys': {
      const keys = listed([options.winKey && 'Windows key', options.altTab && 'Alt + Tab', options.clipboardKey && options.clipboardHistory && 'Win + V']);
      return keys ? `Take over ${keys}` : 'Take over no keys';
    }
    case 'widgetAccounts':
      return listed([options.town ? options.town.name : 'No town yet', options.calendars.length > 0 && some(options.calendars.length, 'calendar'), options.github !== '' && 'GitHub']);
    case 'widgetInside':
      return `${ISLANDS.length} widgets for the bar, all tools and shortcuts`;
    default:
      return '';
  }
}
