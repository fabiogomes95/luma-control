// Resultado da última ação, com o Desfazer.
import { Undo2 } from 'lucide-react';
import type { Action } from '../lib/useAction';
import { Icon } from './Icon';

/** A linha abaixo do título: o que está acontecendo, o que deu certo ou o que falhou. */
export function Resultado({ action, disabled, idle }: { action: Action; disabled: boolean; idle: string }) {
  const { message, activity, last } = action;
  return (
    <div className="outcome" role="status">
      {message ? <p className="error">{message}</p>
        : activity ? <p className="muted">{activity}</p>
        : last ? <><p>{last.text}</p><button className="button quiet" disabled={disabled} onClick={action.undoLast}><Icon of={Undo2} /> Desfazer</button></>
        : <p className="muted">{idle}</p>}
    </div>
  );
}
