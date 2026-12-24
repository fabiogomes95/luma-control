// Moldura do app: menu, situação da TV e a tela escolhida.
import { CalendarDays, House, Images, LayoutGrid, Tv } from 'lucide-react';
import { useState } from 'react';
import { Icon } from '../components/Icon';
import { Notice } from '../components/Notice';
import { core, type Link } from '../lib/core';
import { usePolling } from '../lib/usePolling';
import { Datas } from '../screens/datas/Datas';
import { Fundos } from '../screens/fundos/Fundos';
import { Inicio } from '../screens/inicio/Inicio';
import { Pareamento } from '../screens/pareamento/Pareamento';
import { Series } from '../screens/series/Series';
import { Widgets } from '../screens/widgets/Widgets';

const LINK: Record<Link, { label: string; tone: string }> = {
  online: { label: 'TV conectada', tone: 'ok' },
  offline: { label: 'TV fora do ar', tone: '' },
  luma_closed: { label: 'Luma fechado', tone: 'warning' },
  not_paired: { label: 'Falta parear', tone: 'warning' },
  not_configured: { label: 'Falta parear', tone: 'warning' },
};

const SCREENS = [
  { id: 'inicio', label: 'Início', icon: House, view: Inicio },
  { id: 'fundos', label: 'Fundos', icon: Images, view: Fundos },
  { id: 'widgets', label: 'Widgets', icon: LayoutGrid, view: Widgets },
  { id: 'datas', label: 'Datas', icon: CalendarDays, view: Datas },
  { id: 'series', label: 'Séries', icon: Tv, view: Series },
] as const;

export function App() {
  const [screen, setScreen] = useState<(typeof SCREENS)[number]>(SCREENS[0]);
  const View = screen.view;
  const { data: status, error, refresh } = usePolling(core.status, 15000);
  const link = status ? LINK[status.link] : { label: 'Conectando', tone: '' };
  const pairing = status?.link === 'not_configured' || status?.link === 'not_paired';

  return (
    <div className="app">
      <nav className="nav" aria-label="Telas">
        <strong>Luma Control</strong>
        <div>
          {SCREENS.map((item) => (
            <button key={item.id} aria-current={item === screen ? 'page' : undefined} onClick={() => setScreen(item)}>
              <Icon of={item.icon} /> {item.label}
            </button>
          ))}
        </div>
        <p className="link-state muted" role="status"><i className={`dot ${link.tone}`} />{link.label}</p>
      </nav>
      <main className="main">
        {error && <div className="notices"><Notice action={<button className="button" onClick={() => void refresh()}>Tentar de novo</button>}>{error.message}</Notice></div>}
        {!status && !error && <p className="muted">Procurando a TV</p>}
        {status && (pairing
          ? <Pareamento host={status.host} onPaired={() => void refresh()} />
          : <View status={status} refresh={refresh} />)}
      </main>
    </div>
  );
}
