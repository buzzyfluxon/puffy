const MODIFIER_CODES = new Set(['ControlLeft', 'ControlRight', 'AltLeft', 'AltRight', 'ShiftLeft', 'ShiftRight', 'MetaLeft', 'MetaRight']);

export function comboFromEvent(event: KeyboardEvent): string | null {
  if (MODIFIER_CODES.has(event.code) || !event.code) return null;
  const mods = [event.ctrlKey && 'Ctrl', event.altKey && 'Alt', event.shiftKey && 'Shift', event.metaKey && 'Super'].filter(Boolean);
  const key = /^Key[A-Z]$/.test(event.code) ? event.code.slice(3) : event.code;
  return [...mods, key].join('+');
}

export function prettyHotkey(hotkey: string): string {
  return hotkey
    .split('+')
    .map((part) =>
      part
        .replace(/^Key([A-Z])$/, '$1')
        .replace(/^Digit(\d)$/, '$1')
        .replace(/^Numpad(\d)$/, 'Num $1')
        .replace(/^Arrow/, '')
        .replace(/^Control$/, 'Ctrl')
        .replace(/^Super$/, 'Win'),
    )
    .join(' + ');
}
