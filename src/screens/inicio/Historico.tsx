// Últimas mudanças feitas na TV, com o Desfazer de cada uma.
import { Undo2 } from 'lucide-react';
import { Icon } from '../../components/Icon';
import type { HistoryEntry } from '../../lib/core';
import { formatChange, formatWhen } from '../../lib/format';

type Props = { entries: HistoryEntry[] | null; disabled: boolean; onUndo: (entry: HistoryEntry) => void };

export function Historico({ entries, disabled, onUndo }: Props) {
  return (
    <section className="history">
      <h2>Últimas mudanças</h2>
      {entries?.length === 0 && <p className="muted">Nada foi alterado por este app ainda.</p>}
      <ul>
        {entries?.map((entry) => (
          <li key={entry.id}>
            <span className="when num">{formatWhen(entry.at)}</span>
            <span className="num">
              {formatChange(entry.change)}
              {entry.state === 'pending' && <span className="muted"> · sem confirmação da TV</span>}
            </span>
            {entry.state === 'undone' ? (
              <span className="muted">Desfeita</span>
            ) : (
              <button className="button" disabled={disabled} onClick={() => onUndo(entry)}>
                <Icon of={Undo2} /> Desfazer
              </button>
            )}
          </li>
        ))}
      </ul>
    </section>
  );
}
