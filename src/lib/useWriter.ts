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

  async function write(send: Send, force = false, untested = false): Promise<boolean> {
    setBusy(true);
    setMessage('');
    let done = false;
    try {
      await send(force, untested);
      done = true;
    } catch (failure) {
      const error = asError(failure);
      if (error.code === 'untested') {
        setQuestion({
          title: 'Versão do Luma não testada',
          text: `${error.message} O formato pode ter mudado. A cópia de segurança é feita antes.`,
          action: 'Gravar mesmo assim',
          onAccept: () => void write(send, force, true),
        });
      } else if (error.code === 'conflict') {
        setQuestion({
          title: 'Isto mudou na TV',
          text: 'Alguém alterou este item depois. Continuar agora descarta essa alteração.',
          action: 'Continuar',
          onAccept: () => void write(send, true, untested),
        });
      } else setMessage(error.message);
    }
    await after();
    setBusy(false);
    return done;
  }

  return { busy, message, setMessage, question, setQuestion, write };
}
