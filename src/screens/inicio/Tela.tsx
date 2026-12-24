// Imagem atual da TV. Fora do ar, mantém a última recebida.
import { useRef, useState } from 'react';
import { core, type Preview } from '../../lib/core';
import { usePolling } from '../../lib/usePolling';

export function Tela({ online, away }: { online: boolean; away: string }) {
  const last = useRef<Preview | null>(null);
  const [shown, setShown] = useState<Preview | null>(null);
  const { error } = usePolling(async () => {
    if (!online) return;
    const next = await core.preview(last.current?.key ?? null);
    if (next) {
      last.current = next;
      setShown(next);
    }
  }, 5000);

  const stale = !online || error !== null;
  const caption = !online
    ? shown ? 'Última imagem recebida.' : ''
    : error ? error.message
    : shown && !shown.on_screen ? 'Outro app está aberto na TV. Esta é a tela do Luma.' : 'Tela atual da TV.';

  return (
    <div>
      <div className="screen">
        <span>{online ? 'Carregando imagem' : away}</span>
        {shown && <img className={stale ? 'stale' : ''} src={`data:image/jpeg;base64,${shown.jpeg}`} alt="Tela inicial da TV" />}
      </div>
      <p className="caption muted">{caption}</p>
    </div>
  );
}
