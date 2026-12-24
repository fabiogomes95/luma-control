// Lista usada nas telas de datas e de séries.
import type { ReactNode } from 'react';
import type { Content } from '../lib/core';
import { Notice } from './Notice';

type Props = { content: Content<unknown> | null; loading: boolean; empty: string; children: ReactNode };

/** A lista de um widget que este app escreve, com os avisos sobre o estado dele na TV. */
export function Lista({ content, loading, empty, children }: Props) {
  return (
    <>
      {content?.foreign && <div className="notices"><Notice>A TV já tem um widget deste, feito fora do app. A primeira lista que você salvar entra no lugar dele. Desfazer traz o antigo de volta.</Notice></div>}
      {content?.revision && !content.shown && <div className="notices"><Notice>O widget está desligado. Ligue na tela Widgets para aparecer na TV.</Notice></div>}
      <ul className="rows">
        {!content && loading && <li className="muted">Carregando</li>}
        {content && !content.foreign && content.items.length === 0 && <li className="muted">{empty}</li>}
        {children}
      </ul>
    </>
  );
}
