import { House } from 'lucide-react';
import { Icon } from '../components/Icon';
import { Notice } from '../components/Notice';
import { core, type Link } from '../lib/core';
import { usePolling } from '../lib/usePolling';
import { Inicio } from '../screens/inicio/Inicio';
import { Pareamento } from '../screens/pareamento/Pareamento';

const LINK: Record<Link, { label: string; tone: string }> = {
  online: { label: 'TV conectada', tone: 'ok' },
  offline: { label: 'TV fora do ar', tone: '' },
  not_paired: { label: 'Falta parear', tone: 'warning' },
  not_configured: { label: 'Falta parear', tone: 'warning' },
};

export function App() {
  const { data: status, error, refresh } = usePolling(core.status, 15000);
  const link = status ? LINK[status.link] : { label: 'Conectando', tone: '' };
  const pairing = status?.link === 'not_configured' || status?.link === 'not_paired';

  return (
    <div className="app">
      <nav className="nav" aria-label="Telas">
        <strong>Luma Control</strong>
        <a href="#inicio" aria-current="page"><Icon of={House} /> Início</a>
        <p className="link-state muted" role="status"><i className={`dot ${link.tone}`} />{link.label}</p>
      </nav>
      <main className="main">
        {error && <div className="notices"><Notice action={<button className="button" onClick={() => void refresh()}>Tentar de novo</button>}>{error.message}</Notice></div>}
        {!status && !error && <p className="muted">Procurando a TV</p>}
        {status && (pairing
          ? <Pareamento host={status.host} onPaired={() => void refresh()} />
          : <Inicio status={status} refresh={refresh} />)}
      </main>
    </div>
  );
}
