import { useState } from 'react';

// Text typed into a side panel. The panels unmount when another one is shown,
// so React state alone would put their default script back on return. Kept in
// localStorage too, so it also survives a restart; the map covers a full or
// unavailable storage for the rest of the session.
const memory = new Map<string, string>();

export function storedText(key: string, fallback: string): string {
  const held = memory.get(key);
  if (held !== undefined) return held;
  try {
    return localStorage.getItem(key) ?? fallback;
  } catch {
    return fallback;
  }
}

export function storeText(key: string, value: string): void {
  memory.set(key, value);
  try {
    localStorage.setItem(key, value);
  } catch { /* kept in memory until Studio closes */ }
}

export function usePersistentText(key: string, fallback: string): [string, (value: string | ((previous: string) => string)) => void] {
  const [value, setValue] = useState(() => storedText(key, fallback));
  // Writes the store itself, so text typed just before an unmount is kept
  // whether or not React gets to render it.
  const [set] = useState(() => (next: string | ((previous: string) => string)) => {
    const text = typeof next === 'function' ? next(storedText(key, fallback)) : next;
    storeText(key, text);
    setValue(text);
  });
  return [value, set];
}
