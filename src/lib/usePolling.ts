// Leitura repetida em intervalos.
import { useCallback, useEffect, useRef, useState } from 'react';
import { asError, type CoreError } from './core';

/** Repete a leitura sem sobrepor chamadas e mantém o último valor bom. */
export function usePolling<T>(read: () => Promise<T>, every: number) {
  const [data, setData] = useState<T | null>(null);
  const [error, setError] = useState<CoreError | null>(null);
  const latest = useRef(read);
  const turn = useRef(0);
  latest.current = read;

  const refresh = useCallback(async () => {
    const mine = ++turn.current;
    try {
      const value = await latest.current();
      if (mine !== turn.current) return;
      setData(value);
      setError(null);
    } catch (failure) {
      if (mine === turn.current) setError(asError(failure));
    }
  }, []);

  useEffect(() => {
    let timer: number | undefined;
    let active = true;
    const loop = async () => {
      if (!document.hidden) await refresh();
      if (active) timer = window.setTimeout(loop, every);
    };
    void loop();
    return () => {
      active = false;
      turn.current++;
      window.clearTimeout(timer);
    };
  }, [every, refresh]);

  return { data, error, refresh };
}
