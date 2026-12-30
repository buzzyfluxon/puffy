const EVERY_MS = 100;
const TRIES = 30;

let latest = 0;

function find(text: string): HTMLElement | undefined {
  const main = document.querySelector('main');
  return Array.from(main?.querySelectorAll<HTMLElement>('p, h2, h3, span, b') ?? []).find((element) => element.textContent?.trim() === text);
}

export function spotlight(text: string): void {
  const mine = ++latest;
  const look = (tries: number) => {
    if (mine !== latest) return;
    const found = find(text);
    if (!found) {
      if (tries > 0) window.setTimeout(() => look(tries - 1), EVERY_MS);
      return;
    }
    const row = found.closest<HTMLElement>('li, button') ?? found.parentElement?.parentElement ?? found;
    row.scrollIntoView({ block: 'center' });
    row.animate?.(
      [
        { backgroundColor: 'rgb(var(--accent-rgb) / 0.28)', borderRadius: '12px' },
        { backgroundColor: 'rgb(var(--accent-rgb) / 0.28)', borderRadius: '12px', offset: 0.5 },
        { backgroundColor: 'rgb(var(--accent-rgb) / 0)', borderRadius: '12px' },
      ],
      { duration: 2200, easing: 'ease-out' },
    );
  };
  look(TRIES);
}
