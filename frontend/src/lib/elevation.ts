import { notify } from '../stores/notificationStore';
import { invoke } from './bridge';
import { messageOf } from './errors';

export function restartAsAdmin(): void {
  invoke('app_restart_elevated').catch((error) => notify('high', 'Could not restart as administrator', messageOf(error)));
}
