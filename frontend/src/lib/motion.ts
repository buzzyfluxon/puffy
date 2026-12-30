import type { Transition, Variants } from 'motion/react';


export const springSnappy: Transition = { type: 'spring', stiffness: 520, damping: 38, mass: 0.7 };

export const springSoft: Transition = { type: 'spring', stiffness: 260, damping: 30, mass: 0.9 };

export const fadeTween: Transition = { duration: 0.18, ease: [0.22, 1, 0.36, 1] };

export const fadeRise: Variants = {
  hidden: { opacity: 0, y: 10, scale: 0.985 },
  show: { opacity: 1, y: 0, scale: 1, transition: springSoft },
};

export const staggerChildren: Variants = {
  hidden: {},
  show: { transition: { staggerChildren: 0.045, delayChildren: 0.04 } },
};

export const page: Variants = {
  initial: { opacity: 0, y: 12, filter: 'blur(6px)' },
  enter: { opacity: 1, y: 0, filter: 'blur(0px)', transition: { ...springSoft, opacity: fadeTween, filter: fadeTween } },
  exit: { opacity: 0, y: -6, filter: 'blur(4px)', transition: { duration: 0.12, ease: [0.65, 0, 0.35, 1] } },
};

export const popover: Variants = {
  hidden: { opacity: 0, scale: 0.96, y: -4 },
  show: { opacity: 1, scale: 1, y: 0, transition: springSnappy },
  exit: { opacity: 0, scale: 0.97, transition: { duration: 0.1 } },
};

export const dialog: Variants = {
  hidden: { opacity: 0, scale: 0.95, y: 12 },
  show: { opacity: 1, scale: 1, y: 0, transition: springSoft },
  exit: { opacity: 0, scale: 0.97, y: 6, transition: { duration: 0.14 } },
};

export type MotionLevel = 'full' | 'reduced' | 'off';

export function reducedMotionFor(level: MotionLevel): 'user' | 'always' {
  return level === 'full' ? 'user' : 'always';
}
