import { useEffect, useRef, useState } from 'react';

const SMALL = 3;

export function useGlide(value: number): boolean {
  const last = useRef(value);
  const far = Math.abs(value - last.current) >= SMALL;
  useEffect(() => {
    last.current = value;
  }, [value]);
  return far;
}

export function useShown(): boolean {
  const [shown, setShown] = useState(false);
  useEffect(() => {
    const frame = requestAnimationFrame(() => setShown(true));
    return () => cancelAnimationFrame(frame);
  }, []);
  return shown;
}

const REST_AFTER_MS = 20_000;

export function useRest(): void {
  useEffect(() => {
    const root = document.documentElement;
    let timer: number | undefined;
    const rest = () => root.setAttribute('data-rest', '');
    const wake = () => {
      root.removeAttribute('data-rest');
      window.clearTimeout(timer);
      timer = window.setTimeout(rest, REST_AFTER_MS);
    };
    const touched = () => document.hasFocus() && wake();
    const sleep = () => {
      window.clearTimeout(timer);
      rest();
    };
    if (document.hasFocus()) wake();
    else rest();
    const events = ['pointermove', 'pointerdown', 'keydown', 'wheel'] as const;
    events.forEach((name) => window.addEventListener(name, touched, { passive: true }));
    window.addEventListener('focus', wake);
    window.addEventListener('blur', sleep);
    return () => {
      window.clearTimeout(timer);
      root.removeAttribute('data-rest');
      events.forEach((name) => window.removeEventListener(name, touched));
      window.removeEventListener('focus', wake);
      window.removeEventListener('blur', sleep);
    };
  }, []);
}
