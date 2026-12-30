export function messageOf(error: unknown): string {
  const text = error instanceof Error ? error.message : String(error);
  return text.replace(/^(?:\w*Error:\s*)+/, '').trim() || 'Something went wrong.';
}

export function wasCancelled(error: unknown): boolean {
  return /\bcancell?ed\b/i.test(messageOf(error));
}
