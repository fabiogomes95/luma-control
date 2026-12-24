// Aviso de por que não dá para mudar algo agora: Luma fechado, TV desligada ou erro.
import type { CoreError, Status } from '../lib/core';
import { Notice } from './Notice';

type Props = { status: Status; what: string; error: CoreError | null; onRetry: () => void };

export function ForaDoAr({ status, what, error, onRetry }: Props) {
  if (status.link === 'online' && !error) return null;
  return (
    <div className="notices">
      {status.link === 'luma_closed' ? <Notice>O Luma não está aberto. Ligue a TV ou aperte Home no controle para mudar {what}.</Notice>
        : status.link !== 'online' ? <Notice>A TV está fora do ar. Dá para mudar {what} quando ela ligar.</Notice>
        : <Notice action={<button className="button" onClick={onRetry}>Tentar de novo</button>}>{error?.message}</Notice>}
    </div>
  );
}
