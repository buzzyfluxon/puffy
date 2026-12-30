import type { Monitor } from '../../types/displayColor';

export const ALL = 'all';

export const monitorName = (monitor: Monitor) => monitor.name || 'Built-in screen';
