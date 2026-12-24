// Fecha apps abertos na TV para liberar memória, depois de mostrar quais.
import { Eraser } from 'lucide-react';
import { useState } from 'react';
import { Dialog } from '../../components/Dialog';
import { Icon } from '../../components/Icon';
import { asError, core, type OpenApp } from '../../lib/core';
import { formatNumber } from '../../lib/format';

type Props = { disabled: boolean; onDone: () => void };

export function LiberarRam({ disabled, onDone }: Props) {
  const [apps, setApps] = useState<OpenApp[] | null>(null);
  const [kept, setKept] = useState<string[]>([]);
  const [busy, setBusy] = useState('');
  const [result, setResult] = useState('');

  async function run(doing: string, work: () => Promise<void>) {
    setBusy(doing);
    setResult('');
    try {
      await work();
    } catch (failure) {
      setResult(asError(failure).message);
    }
    setBusy('');
  }

  const look = () => run('Lendo apps abertos', async () => {
    const found = await core.closableApps();
    setKept([]);
    if (found.apps.length) setApps(found.apps);
    else setResult('Nenhum app seu aberto em segundo plano.');
  });

  const close = (ids: string[]) => run('Fechando apps', async () => {
    setApps(null);
    const freed = await core.closeApps(ids);
    const count = freed.closed === 1 ? '1 app fechado' : `${freed.closed} apps fechados`;
    const left = freed.remaining ? ` ${freed.remaining} não ${freed.remaining === 1 ? 'fechou' : 'fecharam'}.` : '';
    setResult(`${count}: de ${formatNumber(freed.before_mb)} para ${formatNumber(freed.after_mb)} MB livres.${left}`);
    onDone();
  });

  const chosen = apps?.filter((app) => !kept.includes(app.id)).map((app) => app.id) ?? [];

  return (
    <>
      <button className="button" disabled={disabled || busy !== ''} onClick={() => void look()}>
        <Icon of={Eraser} /> {busy || 'Liberar RAM'}
      </button>
      <p className="hint muted num" role="status">{result}</p>
      {apps && (
        <Dialog title="Fechar apps em segundo plano?" onClose={() => setApps(null)}>
          <p className="muted">O que não foi salvo dentro deles se perde. O Luma e o app que está na tela continuam abertos.</p>
          <ul className="checks">
            {apps.map((app) => (
              <li key={app.id}>
                <label>
                  <input type="checkbox" checked={!kept.includes(app.id)} onChange={() => setKept((ids) => ids.includes(app.id) ? ids.filter((id) => id !== app.id) : [...ids, app.id])} />
                  {app.title}
                </label>
              </li>
            ))}
          </ul>
          <div className="actions">
            <button className="button" onClick={() => setApps(null)} autoFocus>Cancelar</button>
            <button className="button primary" disabled={!chosen.length} onClick={() => void close(chosen)}>Fechar apps</button>
          </div>
        </Dialog>
      )}
    </>
  );
}
