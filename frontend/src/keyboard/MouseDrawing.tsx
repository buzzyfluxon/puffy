import { memo } from 'react';
import type { PressStore } from './press';
import { useLit } from './usePresses';
import { MOUSE } from './types';

const LEFT = 'M45 4 H25 Q19 4 18 10 L12.5 50 Q12 56 18 56 H39 V17 Q39 11 45 9 Z';
const RIGHT = 'M55 4 H75 Q81 4 82 10 L87.5 50 Q88 56 82 56 H61 V17 Q61 11 55 9 Z';
const BODY = 'M17 62 H83 Q89 62 88 68 L79 136 Q78 145 68 145 H32 Q22 145 21 136 L12 68 Q11 62 17 62 Z';
const UPPER = 'M17 71 Q16.5 67.5 20 68.5 L25 70 Q27.5 71 28 73.5 L30.5 92 Q31 95.5 27.5 95 L23 94 Q20 93.5 19.5 91 Z';
const LOWER = 'M21 101 Q20.5 97.5 24 98.5 L29 100 Q31.5 101 32 103.5 L34.5 122 Q35 125.5 31.5 125 L27 124 Q24 123.5 23.5 121 Z';

const Part = memo(function Part({ id, d, title, store }: { id: number; d: string; title: string; store: PressStore }) {
  const lit = useLit(store, id);
  return (
    <g className="kb-part" data-key={id} data-down={lit}>
      <title>{title}</title>
      <path className="kb-face" d={d} />
      <path className="kb-lit" d={d} />
    </g>
  );
});

const Tick = memo(function Tick({ id, d, store }: { id: number; d: string; store: PressStore }) {
  const lit = useLit(store, id);
  return <path className="kb-tick" data-key={id} data-down={lit} d={d} />;
});

const WHEEL = 'M50 14 Q57 14 57 21 V42 Q57 49 50 49 Q43 49 43 42 V21 Q43 14 50 14 Z';

export function MouseDrawing({ height, wheel, sideButtons, store }: { height: number; wheel: boolean; sideButtons: boolean; store: PressStore }) {
  return (
    <svg className="kb-mouse" viewBox="0 0 96 150" height={height} width={height * 0.64} role="img" aria-label="Mouse">
      <path className="kb-face kb-body" d={BODY} />
      <Part id={MOUSE.left} d={LEFT} title="Left button" store={store} />
      <Part id={MOUSE.right} d={RIGHT} title="Right button" store={store} />
      {wheel && (
        <>
          <Part id={MOUSE.middle} d={WHEEL} title="Wheel" store={store} />
          <Tick id={MOUSE.wheelUp} d="M44 10 L50 4 L56 10" store={store} />
          <Tick id={MOUSE.wheelDown} d="M44 53 L50 59 L56 53" store={store} />
        </>
      )}
      {sideButtons && (
        <>
          <Part id={MOUSE.x2} d={UPPER} title="Mouse button 5" store={store} />
          <Part id={MOUSE.x1} d={LOWER} title="Mouse button 4" store={store} />
        </>
      )}
    </svg>
  );
}
