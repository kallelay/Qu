import { useEffect, useState } from 'react';

/** Whole seconds since `on` became true; 0 while it is false. */
export function useSeconds(on: boolean): number {
  const [n, setN] = useState(0);
  useEffect(() => {
    setN(0);
    if (!on) return;
    const start = Date.now();
    const t = setInterval(() => setN(Math.floor((Date.now() - start) / 1000)), 500);
    return () => clearInterval(t);
  }, [on]);
  return n;
}
