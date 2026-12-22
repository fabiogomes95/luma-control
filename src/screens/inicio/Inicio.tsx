import { RefreshCw } from 'lucide-react';
import { useCallback, useEffect, useState, type ReactNode } from 'react';
import { Confirm, type Question } from '../../components/Confirm';
import { Icon } from '../../components/Icon';
import { Notice } from '../../components/Notice';
import { asError, core, type HistoryEntry, type Rotation, type Status } from '../../lib/core';
import { formatInterval, formatNumber } from '../../lib/format';
import { Historico } from './Historico';
import { Tela } from './Tela';
import { TokenDialog } from './TokenDialog';

const INTERVALS = [1, 5, 15, 30, 60, 180, 360, 1440];

type Props = { status: Status; refresh: () => Promise<void> };

export function Inicio({ status, refresh }: Props) {
  const online = status.link === 'online';
  const [ssh, setSsh] = useState<'ready' | 'unavailable' | null>(null);
  const [entries, setEntries] = useState<HistoryEntry[] | null>(null);
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState('');
  const [question, setQuestion] = useState<Question | null>(null);
  const [asksToken, setAsksToken] = useState(false);
  const [search, setSearch] = useState<'idle' | 'running' | 'none'>('idle');

  const loadHistory = useCallback(async () => {
    try {
      setEntries(await core.history());
    } catch (failure) {
      setMessage(asError(failure).message);
    }
  }, []);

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

  async function write(send: (force: boolean, acceptUntested: boolean) => Promise<void>, force = false, untested = false) {
    setBusy(true);
    setMessage('');
    try {
      await send(force, untested);
    } catch (failure) {
      const error = asError(failure);
      if (error.code === 'untested') {
        setQuestion({
          title: 'Versão do Luma não testada',
          text: `${error.message} O formato pode ter mudado. A cópia de segurança é feita antes.`,
          action: 'Gravar mesmo assim',
          onAccept: () => void write(send, force, true),
        });
      } else if (error.code === 'conflict') {
        setQuestion({
          title: 'O ajuste mudou na TV',
          text: 'Alguém alterou este ajuste depois. Desfazer agora volta ao valor antigo e descarta essa alteração.',
          action: 'Desfazer mesmo assim',
          onAccept: () => void write(send, true, untested),
        });
      } else setMessage(error.message);
    } finally {
      await Promise.all([refresh(), loadHistory()]);
      setBusy(false);
    }
  }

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
          <Tela online={online} />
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
          </section>
          <section>
            <h2>Conexão</h2>
            <dl className="facts num">
              <dt>Endereço</dt><dd>{status.host}</dd>
              <dt>Luma</dt><dd>{status.version?.number ?? 'Fora do ar'}</dd>
              <dt>Glasshouse</dt><dd>{!house ? 'Fora do ar' : house === 'stopped' ? 'Parado' : house === 'ready' ? 'Ativo' : 'Sem acesso'}</dd>
              <dt>SSH</dt><dd>{!online ? 'Fora do ar' : ssh === null ? 'Testando' : ssh === 'ready' ? 'Ativo' : 'Sem acesso'}</dd>
            </dl>
          </section>
          <section>
            <h2 id="rodizio">Rodízio de fundos</h2>
            <select
              className="input num"
              aria-labelledby="rodizio"
              disabled={!online || busy || !status.rotation}
              value={status.rotation ? (!status.rotation.enabled ? 'off' : status.rotation.minutes ?? 'on') : ''}
              onChange={(event) => {
                const choice = event.target.value;
                const kept = status.rotation?.minutes ?? null;
                const next: Rotation = { enabled: choice !== 'off', minutes: choice === 'off' || choice === 'on' ? kept : Number(choice) };
                void write((_, untested) => core.setRotation(next, untested));
              }}
            >
              {!status.rotation && <option value="">Sem leitura</option>}
              <option value="off">Desligado</option>
              {status.rotation?.minutes === null
                ? <option value="on">Ligado, a cada 15 min</option>
                : INTERVALS.map((minutes) => <option key={minutes} value={minutes}>A cada {formatInterval(minutes)}</option>)}
            </select>
            <p className="error" role="alert">{message}</p>
          </section>
        </aside>
      </div>
      {question && <Confirm question={question} onClose={() => setQuestion(null)} />}
      {asksToken && <TokenDialog onClose={() => setAsksToken(false)} onSaved={() => void refresh()} />}
    </>
  );
}
