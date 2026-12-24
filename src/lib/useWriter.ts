// Gravação na TV com confirmações.
import { useState } from 'react';
import type { Question } from '../components/Confirm';
import { asError } from './core';

type Send = (force: boolean, acceptUntested: boolean) => Promise<void>;

/** Uma gravação por vez, com as perguntas que o core exige antes de insistir. */
export function useWriter(after: () => Promise<unknown>) {
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState('');
  const [question, setQuestion] = useState<Question | null>(null);

  /** Só termina depois da resposta à pergunta: quem chamou sabe se gravou de verdade. */
  async function write(send: Send, force = false, untested = false): Promise<boolean> {
    setBusy(true);
    setMessage('');
    let done = false;
    let ask: { title: string; text: string; action: string; force: boolean; untested: boolean } | null = null;
    try {
      await send(force, untested);
      done = true;
    } catch (failure) {
      const error = asError(failure);
      if (error.code === 'untested') {
        ask = {
          title: 'Versão do Luma não testada',
          text: `${error.message} O formato pode ter mudado. A cópia de segurança é feita antes.`,
          action: 'Gravar mesmo assim',
          force,
          untested: true,
        };
      } else if (error.code === 'conflict') {
        ask = {
          title: 'Isto mudou na TV',
          text: 'Alguém alterou este item depois. Continuar agora descarta essa alteração.',
          action: 'Continuar',
          force: true,
          untested,
        };
      } else setMessage(error.message);
    }
    await after();
    setBusy(false);
    if (!ask) return done;
    const { title, text, action, ...next } = ask;
    return new Promise((resolve) => setQuestion({
      title,
      text,
      action,
      onAccept: () => resolve(write(send, next.force, next.untested)),
      onCancel: () => resolve(false),
    }));
  }

  return { busy, message, setMessage, question, setQuestion, write };
}
