import { legend, type KeyDef } from './keys';

const ICONS = {
  windows: 'M1 1h6.3v6.3H1zM8.7 1H15v6.3H8.7zM1 8.7h6.3V15H1zM8.7 8.7H15V15H8.7z',
  menu: 'M2 1h12v14H2zM3.6 2.6v10.8h8.8V2.6zM5 4.5h6V6H5zM5 7.25h6v1.5H5zM5 10h6v1.5H5z',
};

export function KeyFace({ def, letters, symbols }: { def: KeyDef; letters: Record<number, string>; symbols: boolean }) {
  if (symbols && def.icon) {
    return (
      <svg className="kb-icon" viewBox="0 0 16 16" width="1.1em" height="1.1em" fill="currentColor" role="img" aria-label={def.label} data-icon={def.icon}>
        <path d={ICONS[def.icon]} fillRule="evenodd" />
      </svg>
    );
  }
  return <span>{legend(def, letters, symbols)}</span>;
}
