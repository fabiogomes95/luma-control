// Ação que grava na TV e pode ser desfeita.
import { useState } from 'react';
import { core } from './core';
import { useWriter } from './useWriter';

/** Gravação com aviso de andamento e o Desfazer da última mudança. */
export function useAction(after: () => Promise<unknown>) {
  const writer = useWriter(after);
  const [activity, setActivity] = useState('');
  const [last, setLast] = useState<{ id: number; text: string } | null>(null);

  async function run(doing: string, done: string, send: (untested: boolean, force: boolean) => Promise<void>) {
    setActivity(doing);
    setLast(null);
    const before = (await core.history())[0]?.id;
    const ok = await writer.write(async (force, untested) => {
      await send(untested, force);
      const entry = (await core.history())[0];
      if (entry && entry.id !== before) setLast({ id: entry.id, text: done });
    });
    setActivity('');
    return ok;
  }

  function undoLast() {
    if (!last) return;
    setLast(null);
    void writer.write((force, untested) => core.undo(last.id, force, untested));
  }

  return { ...writer, activity, last, run, undoLast };
}

export type Action = ReturnType<typeof useAction>;
