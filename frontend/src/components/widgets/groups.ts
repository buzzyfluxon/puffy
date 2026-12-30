import type { WidgetOptions } from '../../types/widgets';
import { moveIsland } from './catalog';


type Groups = Pick<WidgetOptions, 'combine' | 'groups'>;

export const groupOf = ({ combine, groups }: Groups, id: string) => (combine ? groups.findIndex((group) => group.includes(id)) : -1);

export const together = (options: Groups) => (a: string, b: string) => {
  const group = groupOf(options, a);
  return group >= 0 && group === groupOf(options, b);
};

export function gathered(order: string[], options: Groups): string[] {
  if (!options.combine) return order;
  return options.groups.reduce((all, group) => {
    const at = all.findIndex((id) => group.includes(id));
    if (at < 0) return all;
    const rest = all.filter((id) => !group.includes(id));
    return [...rest.slice(0, at), ...all.filter((id) => group.includes(id)), ...rest.slice(at)];
  }, order);
}

export function toggleSection(groups: string[][], index: number, id: string): string[][] {
  return groups.map((group, k) => {
    if (k === index && !group.includes(id)) return [...group, id];
    return group.filter((other) => other !== id);
  });
}

export function moveInBar(order: string[], index: number, step: -1 | 1, options: Groups): string[] {
  const id = order[index]!;
  const other = order[index + step];
  if (other === undefined) return order;
  const same = together(options);
  if (same(id, other)) return moveIsland(order, index, step);
  const block = (of: string) => order.filter((item) => item === of || same(item, of));
  const [mine, theirs] = [block(id), block(other)];
  if (mine.length === 1 && theirs.length === 1) return moveIsland(order, index, step);
  if (order.at(-1) === 'show-desktop' && (theirs.includes('show-desktop') || mine.includes('show-desktop'))) return order;
  const from = Math.min(order.indexOf(mine[0]!), order.indexOf(theirs[0]!));
  const next = [...order];
  next.splice(from, mine.length + theirs.length, ...(step === 1 ? [...theirs, ...mine] : [...mine, ...theirs]));
  return next;
}

export function runs(order: string[], options: Groups): string[][] {
  const same = together(options);
  return order.reduce<string[][]>((all, id) => {
    const last = all.at(-1);
    if (last && same(last[0]!, id)) last.push(id);
    else all.push([id]);
    return all;
  }, []);
}
