export interface KeyDef {
  scan: number;
  dom: string;
  name: string;
  label: string;
  symbol?: string;
  icon?: 'windows' | 'menu';
  x: number;
  y: number;
  w: number;
  h: number;
}

type Row = [scan: number, dom: string, name: string, label: string, x: number, y: number, w?: number, h?: number, symbol?: string];

const ROWS: Row[] = [
  [0x01, 'Escape', 'Escape', 'Esc', 0, 0],
  [0x3b, 'F1', 'F1', 'F1', 2, 0],
  [0x3c, 'F2', 'F2', 'F2', 3, 0],
  [0x3d, 'F3', 'F3', 'F3', 4, 0],
  [0x3e, 'F4', 'F4', 'F4', 5, 0],
  [0x3f, 'F5', 'F5', 'F5', 6.5, 0],
  [0x40, 'F6', 'F6', 'F6', 7.5, 0],
  [0x41, 'F7', 'F7', 'F7', 8.5, 0],
  [0x42, 'F8', 'F8', 'F8', 9.5, 0],
  [0x43, 'F9', 'F9', 'F9', 11, 0],
  [0x44, 'F10', 'F10', 'F10', 12, 0],
  [0x57, 'F11', 'F11', 'F11', 13, 0],
  [0x58, 'F12', 'F12', 'F12', 14, 0],
  [0xe037, 'PrintScreen', 'Print screen', 'PrtSc', 15.25, 0],
  [0x46, 'ScrollLock', 'Scroll lock', 'ScrLk', 16.25, 0],
  [0xe11d, 'Pause', 'Pause', 'Pause', 17.25, 0],
  [0x29, 'Backquote', 'Grave accent', '`', 0, 1.25],
  [0x02, 'Digit1', '1', '1', 1, 1.25],
  [0x03, 'Digit2', '2', '2', 2, 1.25],
  [0x04, 'Digit3', '3', '3', 3, 1.25],
  [0x05, 'Digit4', '4', '4', 4, 1.25],
  [0x06, 'Digit5', '5', '5', 5, 1.25],
  [0x07, 'Digit6', '6', '6', 6, 1.25],
  [0x08, 'Digit7', '7', '7', 7, 1.25],
  [0x09, 'Digit8', '8', '8', 8, 1.25],
  [0x0a, 'Digit9', '9', '9', 9, 1.25],
  [0x0b, 'Digit0', '0', '0', 10, 1.25],
  [0x0c, 'Minus', 'Minus', '-', 11, 1.25],
  [0x0d, 'Equal', 'Equals', '=', 12, 1.25],
  [0x0e, 'Backspace', 'Backspace', 'Backspace', 13, 1.25, 2, 1, '⟵'],
  [0x0f, 'Tab', 'Tab', 'Tab', 0, 2.25, 1.5, 1, '⇥'],
  [0x10, 'KeyQ', 'Q', 'Q', 1.5, 2.25],
  [0x11, 'KeyW', 'W', 'W', 2.5, 2.25],
  [0x12, 'KeyE', 'E', 'E', 3.5, 2.25],
  [0x13, 'KeyR', 'R', 'R', 4.5, 2.25],
  [0x14, 'KeyT', 'T', 'T', 5.5, 2.25],
  [0x15, 'KeyY', 'Y', 'Y', 6.5, 2.25],
  [0x16, 'KeyU', 'U', 'U', 7.5, 2.25],
  [0x17, 'KeyI', 'I', 'I', 8.5, 2.25],
  [0x18, 'KeyO', 'O', 'O', 9.5, 2.25],
  [0x19, 'KeyP', 'P', 'P', 10.5, 2.25],
  [0x1a, 'BracketLeft', 'Left bracket', '[', 11.5, 2.25],
  [0x1b, 'BracketRight', 'Right bracket', ']', 12.5, 2.25],
  [0x2b, 'Backslash', 'Backslash', '\\', 13.5, 2.25, 1.5],
  [0x3a, 'CapsLock', 'Caps lock', 'Caps', 0, 3.25, 1.75, 1, '⇪'],
  [0x1e, 'KeyA', 'A', 'A', 1.75, 3.25],
  [0x1f, 'KeyS', 'S', 'S', 2.75, 3.25],
  [0x20, 'KeyD', 'D', 'D', 3.75, 3.25],
  [0x21, 'KeyF', 'F', 'F', 4.75, 3.25],
  [0x22, 'KeyG', 'G', 'G', 5.75, 3.25],
  [0x23, 'KeyH', 'H', 'H', 6.75, 3.25],
  [0x24, 'KeyJ', 'J', 'J', 7.75, 3.25],
  [0x25, 'KeyK', 'K', 'K', 8.75, 3.25],
  [0x26, 'KeyL', 'L', 'L', 9.75, 3.25],
  [0x27, 'Semicolon', 'Semicolon', ';', 10.75, 3.25],
  [0x28, 'Quote', 'Apostrophe', '\'', 11.75, 3.25],
  [0x1c, 'Enter', 'Enter', 'Enter', 12.75, 3.25, 2.25, 1, '↵'],
  [0x2a, 'ShiftLeft', 'Left Shift', 'Shift', 0, 4.25, 2.25, 1, '⇧'],
  [0x2c, 'KeyZ', 'Z', 'Z', 2.25, 4.25],
  [0x2d, 'KeyX', 'X', 'X', 3.25, 4.25],
  [0x2e, 'KeyC', 'C', 'C', 4.25, 4.25],
  [0x2f, 'KeyV', 'V', 'V', 5.25, 4.25],
  [0x30, 'KeyB', 'B', 'B', 6.25, 4.25],
  [0x31, 'KeyN', 'N', 'N', 7.25, 4.25],
  [0x32, 'KeyM', 'M', 'M', 8.25, 4.25],
  [0x33, 'Comma', 'Comma', ',', 9.25, 4.25],
  [0x34, 'Period', 'Full stop', '.', 10.25, 4.25],
  [0x35, 'Slash', 'Slash', '/', 11.25, 4.25],
  [0x36, 'ShiftRight', 'Right Shift', 'Shift', 12.25, 4.25, 2.75, 1, '⇧'],
  [0x1d, 'ControlLeft', 'Left Ctrl', 'Ctrl', 0, 5.25, 1.25],
  [0xe05b, 'MetaLeft', 'Left Windows key', 'Win', 1.25, 5.25, 1.25],
  [0x38, 'AltLeft', 'Left Alt', 'Alt', 2.5, 5.25, 1.25],
  [0x39, 'Space', 'Space', 'Space', 3.75, 5.25, 6.25, 1, ''],
  [0xe038, 'AltRight', 'Right Alt', 'Alt', 10, 5.25, 1.25],
  [0xe05c, 'MetaRight', 'Right Windows key', 'Win', 11.25, 5.25, 1.25],
  [0xe05d, 'ContextMenu', 'Menu', 'Menu', 12.5, 5.25, 1.25],
  [0xe01d, 'ControlRight', 'Right Ctrl', 'Ctrl', 13.75, 5.25, 1.25],
  [0xe052, 'Insert', 'Insert', 'Ins', 15.25, 1.25],
  [0xe047, 'Home', 'Home', 'Home', 16.25, 1.25],
  [0xe049, 'PageUp', 'Page up', 'PgUp', 17.25, 1.25],
  [0xe053, 'Delete', 'Delete', 'Del', 15.25, 2.25],
  [0xe04f, 'End', 'End', 'End', 16.25, 2.25],
  [0xe051, 'PageDown', 'Page down', 'PgDn', 17.25, 2.25],
  [0xe048, 'ArrowUp', 'Up arrow', '↑', 16.25, 4.25],
  [0xe04b, 'ArrowLeft', 'Left arrow', '←', 15.25, 5.25],
  [0xe050, 'ArrowDown', 'Down arrow', '↓', 16.25, 5.25],
  [0xe04d, 'ArrowRight', 'Right arrow', '→', 17.25, 5.25],
  [0x45, 'NumLock', 'Num lock', 'Num', 18.5, 1.25],
  [0xe035, 'NumpadDivide', 'Numpad divide', '/', 19.5, 1.25],
  [0x37, 'NumpadMultiply', 'Numpad multiply', '*', 20.5, 1.25],
  [0x4a, 'NumpadSubtract', 'Numpad minus', '-', 21.5, 1.25],
  [0x47, 'Numpad7', 'Numpad 7', '7', 18.5, 2.25],
  [0x48, 'Numpad8', 'Numpad 8', '8', 19.5, 2.25],
  [0x49, 'Numpad9', 'Numpad 9', '9', 20.5, 2.25],
  [0x4b, 'Numpad4', 'Numpad 4', '4', 18.5, 3.25],
  [0x4c, 'Numpad5', 'Numpad 5', '5', 19.5, 3.25],
  [0x4d, 'Numpad6', 'Numpad 6', '6', 20.5, 3.25],
  [0x4f, 'Numpad1', 'Numpad 1', '1', 18.5, 4.25],
  [0x50, 'Numpad2', 'Numpad 2', '2', 19.5, 4.25],
  [0x51, 'Numpad3', 'Numpad 3', '3', 20.5, 4.25],
  [0x4e, 'NumpadAdd', 'Numpad plus', '+', 21.5, 2.25, 1, 2],
  [0xe01c, 'NumpadEnter', 'Numpad Enter', 'Enter', 21.5, 4.25, 1, 2, '↵'],
  [0x52, 'Numpad0', 'Numpad 0', '0', 18.5, 5.25, 2],
  [0x53, 'NumpadDecimal', 'Numpad decimal', '.', 20.5, 5.25],
];

const ICONS: Record<number, 'windows' | 'menu'> = { 0xe05b: 'windows', 0xe05c: 'windows', 0xe05d: 'menu' };

export const ALL_KEYS: KeyDef[] = ROWS.map(([scan, dom, name, label, x, y, w = 1, h = 1, symbol]) => {
  const icon = ICONS[scan];
  return { scan, dom, name, label, x, y, w, h, ...(symbol === undefined ? {} : { symbol }), ...(icon ? { icon } : {}) };
});

export const KEY_BY_SCAN = new Map(ALL_KEYS.map((key) => [key.scan, key]));
export const KEY_BY_DOM = new Map(ALL_KEYS.map((key) => [key.dom, key]));

export const BOARD = { width: 22.5, height: 6.25 };

const codes = (...doms: string[]) => doms.map((dom) => KEY_BY_DOM.get(dom)!.scan);

export const PRESETS: { name: string; keys: number[] }[] = [
  {
    name: 'Left half',
    keys: codes(
      'Escape', 'Digit1', 'Digit2', 'Digit3', 'Digit4', 'Digit5',
      'Tab', 'KeyQ', 'KeyW', 'KeyE', 'KeyR', 'KeyT',
      'CapsLock', 'KeyA', 'KeyS', 'KeyD', 'KeyF', 'KeyG',
      'ShiftLeft', 'KeyZ', 'KeyX', 'KeyC', 'KeyV', 'KeyB',
      'ControlLeft', 'AltLeft', 'Space',
    ),
  },
  { name: 'WASD', keys: codes('KeyW', 'KeyA', 'KeyS', 'KeyD') },
  { name: 'Arrows', keys: codes('ArrowUp', 'ArrowLeft', 'ArrowDown', 'ArrowRight') },
  { name: 'Numpad', keys: ALL_KEYS.filter((key) => key.x >= 18.5).map((key) => key.scan) },
  { name: 'Whole keyboard', keys: ALL_KEYS.map((key) => key.scan) },
];

const RIGHT_ALT = 0xe038;

export function legend(key: KeyDef, letters: Record<number, string>, symbols: boolean): string {
  const asked = key.scan === RIGHT_ALT || (key.label.length === 1 && key.x < 15.25);
  const typed = asked ? letters[key.scan] : undefined;
  return typed ?? (symbols ? (key.symbol ?? key.label) : key.label);
}
