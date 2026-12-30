import { useId } from 'react';
import { cn } from '../../lib/cn';
import { useWidgetsStore } from '../../stores/widgetsStore';
import type { WidgetOptions } from '../../types/widgets';
import { onRadioKeys } from '../ui/radioKeys';

type Style = WidgetOptions['switcherStyle'];

const STYLES: { value: Style; label: string; text: string }[] = [
  { value: 'grid', label: 'Grid', text: 'All windows side by side.' },
  { value: 'flip', label: 'Flip 3D', text: 'A stack in space. The chosen window is in front, the next ones wait behind it.' },
  { value: 'cover', label: 'Cover flow', text: 'The chosen window in the middle, the others turned to the sides.' },
];

type Point = [number, number];
type Corners = [Point, Point, Point, Point];
const points = (corners: Corners) => corners.map((point) => point.join(',')).join(' ');
const mirrored = ([topLeft, topRight, bottomRight, bottomLeft]: Corners): Corners => [
  bottomLeft, bottomRight, [bottomRight[0], 2 * bottomRight[1] - topRight[1]], [bottomLeft[0], 2 * bottomLeft[1] - topLeft[1]],
];

const FLIP: Corners[] = [
  [[43, 21], [90, 26], [90, 53], [43, 58]],
  [[50, 23], [99, 28], [99, 57], [50, 63]],
  [[58, 25], [110, 30], [110, 62], [58, 69]],
  [[67, 27], [123, 33], [123, 67], [67, 76]],
];
const COVER: Corners[] = [
  [[20, 34], [38, 36], [38, 56], [20, 58]],
  [[140, 34], [122, 36], [122, 56], [140, 58]],
  [[30, 32], [56, 35], [56, 56], [30, 59]],
  [[130, 32], [104, 35], [104, 56], [130, 59]],
  [[55, 31], [105, 31], [105, 59], [55, 59]],
];

function Window({ corners, chosen }: { corners: Corners; chosen: boolean }) {
  const [topLeft, topRight] = corners;
  const title = (share: number): Point => [topLeft[0] + (topRight[0] - topLeft[0]) * share, topLeft[1] + (topRight[1] - topLeft[1]) * share + 4];
  const [from, to] = [title(0.1), title(0.9)];
  return (
    <g>
      <polygon points={points(corners)} style={{ fill: chosen ? 'var(--accent)' : 'var(--surface-2)', stroke: 'var(--border-strong)' }} strokeWidth={0.8} strokeLinejoin="round" />
      <line x1={from[0]} y1={from[1]} x2={to[0]} y2={to[1]} style={{ stroke: chosen ? 'var(--on-accent)' : 'var(--faint)' }} strokeWidth={1.4} strokeLinecap="round" opacity={0.6} />
    </g>
  );
}

function Picture({ style, reflections }: { style: Style; reflections: boolean }) {
  const windows = style === 'flip' ? FLIP : COVER;
  const id = useId();
  return (
    <svg viewBox="0 0 160 90" className="block w-full rounded-[10px]" style={{ background: 'var(--surface-sunken)' }} aria-hidden>
      {style === 'grid'
        ? [0, 1, 2, 3, 4, 5].map((index) => {
            const [x, y] = [27 + (index % 3) * 37, 20 + Math.floor(index / 3) * 27];
            return <Window key={index} chosen={index === 1} corners={[[x, y], [x + 32, y], [x + 32, y + 22], [x, y + 22]]} />;
          })
        : (
          <>
            {style === 'cover' && reflections && (
              <>
                {(['var(--accent)', 'var(--border-strong)'] as const).map((colour, index) => (
                  <linearGradient key={colour} id={`${id}-${index}`} gradientUnits="userSpaceOnUse" x1={0} x2={0} y1={56} y2={76}>
                    <stop offset={0} style={{ stopColor: colour, stopOpacity: 0.45 }} />
                    <stop offset={1} style={{ stopColor: colour, stopOpacity: 0 }} />
                  </linearGradient>
                ))}
                {windows.map((corners, index) => <polygon key={index} points={points(mirrored(corners))} fill={`url(#${id}-${index === windows.length - 1 ? 0 : 1})`} />)}
              </>
            )}
            {windows.map((corners, index) => <Window key={index} corners={corners} chosen={index === windows.length - 1} />)}
            {style === 'cover' && (
              <>
                <rect x={52} y={80} width={56} height={2.6} rx={1.3} style={{ fill: 'var(--border-strong)' }} />
                <rect x={74} y={80} width={12} height={2.6} rx={1.3} style={{ fill: 'var(--text)' }} />
              </>
            )}
            {style === 'flip' && <rect x={64} y={82} width={32} height={2.6} rx={1.3} style={{ fill: 'var(--faint)' }} />}
          </>
        )}
    </svg>
  );
}

export function SwitcherStyles({ options }: { options: WidgetOptions }) {
  const set = useWidgetsStore((s) => s.set);
  return (
    <div role="radiogroup" aria-label="Style of the window switcher" onKeyDown={onRadioKeys} className="grid grid-cols-1 gap-3 sm:grid-cols-3">
      {STYLES.map(({ value: style, label, text }) => {
        const chosen = style === options.switcherStyle;
        return (
          <button
            key={style} type="button" role="radio" aria-checked={chosen} aria-label={label} tabIndex={chosen ? 0 : -1} onClick={() => set('switcherStyle', style)}
            className={cn('flex flex-col gap-2 rounded-[14px] border p-2 text-left transition-colors', chosen ? 'border-accent' : 'border-[var(--border)] hover:bg-[var(--hover)]')}
          >
            <Picture style={style} reflections={options.switcherReflections} />
            <span className="px-1 pb-0.5">
              <span className="block text-[12.5px] font-semibold text-text">{label}</span>
              <span className="block text-[11.5px] leading-snug text-muted">{text}</span>
            </span>
          </button>
        );
      })}
    </div>
  );
}
