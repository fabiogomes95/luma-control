// Tela inicial: situação da TV, saudação, memória e histórico.
import { RefreshCw } from 'lucide-react';
import { useCallback, useEffect, useState, type ReactNode } from 'react';
import { Confirm } from '../../components/Confirm';
import { Icon } from '../../components/Icon';
import { Notice } from '../../components/Notice';
import { asError, core, type HistoryEntry, type Status } from '../../lib/core';
import { formatNumber } from '../../lib/format';
import { useWriter } from '../../lib/useWriter';
import { Historico } from './Historico';
import { LiberarRam } from './LiberarRam';
import { Saudacao } from './Saudacao';
import { Tela } from './Tela';
import { TokenDialog } from './TokenDialog';

type Props = { status: Status; refresh: () => Promise<void> };

export function Inicio({ status, refresh }: Props) {
  const online = status.link === 'online';
  const [ssh, setSsh] = useState<'ready' | 'unavailable' | null>(null);
  const [entries, setEntries] = useState<HistoryEntry[] | null>(null);
  const [asksToken, setAsksToken] = useState(false);
  const [search, setSearch] = useState<'idle' | 'running' | 'none'>('idle');

  const loadHistory = useCallback(async () => {
    setEntries(await core.history().catch(() => []));
  }, []);
  const { busy, message, setMessage, question, setQuestion, write } = useWriter(() => Promise.all([refresh(), loadHistory()]));

  const checkSsh = useCallback(async () => {
    setSsh(null);
    setSsh(await core.checkSsh().catch(() => 'unavailable' as const));
  }, []);

  useEffect(() => void loadHistory(), [loadHistory]);
  useEffect(() => {
    if (online) {
      setSearch('idle');
      void checkSsh();
    } else setSsh(null);
  }, [online, checkSsh]);

  async function find() {
    setSearch('running');
    try {
      const found = (await core.discover()).filter((host) => host !== status.host);
      const host = found[0];
      if (!host) return setSearch('none');
      setSearch('idle');
      setQuestion({
        title: 'TV encontrada em outro endereço',
        text: `Há um Luma respondendo em ${host}. O app estava usando ${status.host}.`,
        action: 'Usar este endereço',
        onAccept: () => void core.moveTo(host).then(refresh, (failure) => setMessage(asError(failure).message)),
      });
    } catch (failure) {
      setSearch('idle');
      setMessage(asError(failure).message);
    }
  }

  const notices: ReactNode[] = [];
  if (status.link === 'offline') {
    notices.push(
      <Notice key="offline" action={<button className="button" disabled={search === 'running'} onClick={() => void find()}>{search === 'running' ? 'Procurando' : 'Procurar na rede'}</button>}>
        {search === 'none'
          ? 'Nenhuma outra TV com o Luma foi encontrada na rede. O app volta sozinho quando ela ligar.'
          : 'A TV não respondeu. Se ela está ligada, o IP pode ter mudado.'}
      </Notice>,
    );
  }
  if (status.link === 'luma_closed') {
    notices.push(<Notice key="closed">A TV responde, mas o Luma não está aberto. Ligue a TV ou aperte Home no controle.</Notice>);
  }
  if (status.version && !status.version.tested) {
    notices.push(<Notice key="version">O Luma {status.version.number} ainda não foi testado com este app. Ele vai pedir confirmação antes de gravar.</Notice>);
  }
  const house = status.glasshouse?.state;
  if (house === 'stopped') notices.push(<Notice key="gh">O Glasshouse está parado ou não respondeu, então a RAM não aparece.</Notice>);
  if (house === 'no_token' || house === 'token_refused') {
    notices.push(
      <Notice key="token" action={<button className="button" onClick={() => setAsksToken(true)}>Informar token</button>}>
        {house === 'no_token' ? 'Falta o token de leitura do Glasshouse para mostrar a RAM.' : 'O Glasshouse recusou o token de leitura guardado.'}
      </Notice>,
    );
  }
  if (ssh === 'unavailable') {
    notices.push(<Notice key="ssh" action={<button className="button" onClick={() => void checkSsh()}>Testar de novo</button>}>O SSH da TV não respondeu com a sua chave. Só a troca de ícones e o reinício dependem dele.</Notice>);
  }

  const memory = status.glasshouse?.state === 'ready' ? status.glasshouse.memory : null;
  const used = memory ? Math.round((1 - memory.available_mb / memory.total_mb) * 100) : 0;

  return (
    <>
      <header className="head">
        <h1>Início</h1>
        <button className="button" onClick={() => void refresh()}><Icon of={RefreshCw} /> Atualizar</button>
      </header>
      {notices.length > 0 && <div className="notices">{notices}</div>}
      <div className="inicio">
        <div>
          <Tela online={online} away={status.link === 'luma_closed' ? 'Luma fechado' : 'TV fora do ar'} />
          <Historico
            entries={entries}
            disabled={busy || !online}
            onUndo={(entry) => void write((force, untested) => core.undo(entry.id, force, untested))}
          />
        </div>
        <aside className="side">
          <section>
            <h2>RAM livre</h2>
            <div className="ram-block num">
              <p className="ram">{memory ? formatNumber(memory.available_mb) : <span className="muted">Sem leitura</span>}{memory && <small> MB</small>}</p>
              {memory && <><div className="meter"><i style={{ width: `${used}%` }} /></div><p className="muted">{used}% de {formatNumber(memory.total_mb)} MB em uso</p></>}
            </div>
            <LiberarRam disabled={busy || ssh !== 'ready'} onDone={() => void refresh()} />
          </section>
          <section>
            <h2>Conexão</h2>
            <dl className="facts num">
              <dt>Endereço</dt><dd>{status.host}</dd>
              <dt>Luma</dt><dd>{status.version?.number ?? (status.link === 'luma_closed' ? 'Fechado' : 'Fora do ar')}</dd>
              <dt>Glasshouse</dt><dd>{!house ? 'Fora do ar' : house === 'stopped' ? 'Parado' : house === 'ready' ? 'Ativo' : 'Sem acesso'}</dd>
              <dt>SSH</dt><dd>{!online ? 'Não testado' : ssh === null ? 'Testando' : ssh === 'ready' ? 'Ativo' : 'Sem acesso'}</dd>
            </dl>
          </section>
          <Saudacao name={status.greeting} disabled={busy || !online} onSave={(name) => void write((_, untested) => core.setGreeting(name, untested))} />
          <p className="error" role="alert">{message}</p>
        </aside>
      </div>
      {question && <Confirm question={question} onClose={() => setQuestion(null)} />}
      {asksToken && <TokenDialog onClose={() => setAsksToken(false)} onSaved={() => void refresh()} />}
    </>
  );
}
