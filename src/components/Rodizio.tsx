// Escolha do intervalo do rodízio de fundos.
import type { Rotation } from '../lib/core';
import { formatInterval } from '../lib/format';

const INTERVALS = [1, 5, 15, 30, 60, 180, 360, 1440];

type Props = { rotation: Rotation | null; disabled: boolean; onChange: (next: Rotation) => void };

export function Rodizio({ rotation, disabled, onChange }: Props) {
  const kept = rotation?.minutes ?? null;
  return (
    <select
      className="input num"
      aria-label="Rodízio de fundos"
      disabled={disabled || !rotation}
      value={rotation ? (!rotation.enabled ? 'off' : rotation.minutes ?? 'on') : ''}
      onChange={({ target: { value } }) =>
        onChange({ enabled: value !== 'off', minutes: value === 'off' || value === 'on' ? kept : Number(value) })
      }
    >
      {!rotation && <option value="">Sem leitura</option>}
      <option value="off">Rodízio desligado</option>
      {kept === null
        ? <option value="on">Trocar a cada 15 min</option>
        : INTERVALS.map((minutes) => <option key={minutes} value={minutes}>Trocar a cada {formatInterval(minutes)}</option>)}
    </select>
  );
}
