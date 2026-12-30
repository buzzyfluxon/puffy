import type { KeyboardEvent } from 'react';

const STEP: Record<string, number> = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 };

export function onRadioKeys(event: KeyboardEvent<HTMLElement>): void {
  const step = STEP[event.key];
  const options = Array.from(event.currentTarget.querySelectorAll<HTMLElement>('[role="radio"]'));
  const index = options.indexOf(document.activeElement as HTMLElement);
  if (step === undefined || index < 0) return;
  event.preventDefault();
  const next = options[(index + step + options.length) % options.length];
  next?.focus();
  next?.click();
}
