import { notify } from '../stores/notificationStore';
import { invoke } from './bridge';
import { messageOf } from './errors';

export function openPath(path: string): void {
  invoke('file_open', { path }).catch((error) => notify('high', 'Could not open', messageOf(error)));
}

export function openLink(url: `https://${string}`): void {
  openPath(url);
}
