// Tela das séries acompanhadas no widget: buscar, ordenar e remover.
import { ArrowDown, ArrowUp, Plus, Search, Trash2 } from 'lucide-react';
import { useEffect, useState, type FormEvent } from 'react';
import { Confirm } from '../../components/Confirm';
import { ForaDoAr } from '../../components/ForaDoAr';
import { Icon } from '../../components/Icon';
import { Lista } from '../../components/Lista';
import { Resultado } from '../../components/Resultado';
import { asError, core, type Episode, type FoundShow, type Show, type Status } from '../../lib/core';
import { formatDate } from '../../lib/format';
import { useAction } from '../../lib/useAction';
import { usePolling } from '../../lib/usePolling';

// O Luma aceita três fontes por widget; o core confere o mesmo limite.
const LIMIT = 3;

type Props = { status: Status; refresh: () => Promise<void> };

function describe(episode: Episode | null | undefined) {
  if (episode === null) return 'TVmaze não respondeu';
  if (!episode) return 'Buscando data';
  if (!episode.date) return episode.ended ? 'Encerrada' : 'Sem data anunciada';
  const part = episode.season && episode.number ? `T${episode.season} E${episode.number} · ` : '';
  return part + formatDate(episode.date);
}

export function Series({ status, refresh }: Props) {
  const { data, error, refresh: reload } = usePolling(core.shows, 20000);
  const action = useAction(() => Promise.all([refresh(), reload()]));
  const [text, setText] = useState('');
  const [found, setFound] = useState<FoundShow[] | null>(null);
  const [searching, setSearching] = useState(false);
  const [episodes, setEpisodes] = useState<Record<number, Episode | null>>({});
  const locked = action.busy || status.link !== 'online' || !data;
  const items = data?.items ?? [];
  const ids = items.map((item) => item.id).join();

  useEffect(() => {
    let active = true;
    for (const id of ids ? ids.split(',').map(Number) : []) {
      core.nextEpisode(id).then(
        (episode) => { if (active) setEpisodes((known) => ({ ...known, [id]: episode })); },
        () => { if (active) setEpisodes((known) => ({ ...known, [id]: null })); },
      );
    }
    return () => { active = false; };
  }, [ids]);

  const save = (next: Show[], done: string) => action.run('Testando no Luma e gravando.', done, (untested, force) => core.saveShows(next, data?.revision ?? null, force, untested));

  async function search(event: FormEvent) {
    event.preventDefault();
    setSearching(true);
    action.setMessage('');
    try {
      setFound(await core.searchShows(text));
    } catch (failure) {
      action.setMessage(asError(failure).message);
    }
    setSearching(false);
  }

  async function add({ id, name }: FoundShow) {
    if (await save([...items, { id, name: [...name].slice(0, 32).join('').trim() }], `${name} adicionada.`)) {
      setFound(null);
      setText('');
    }
  }

  function askRemove(item: Show) {
    action.setQuestion({
      title: `Remover ${item.name}?`,
      text: 'A série sai da TV. Você pode desfazer depois.',
      action: 'Remover',
      onAccept: () => void save(items.filter((other) => other.id !== item.id), `${item.name} removida.`),
    });
  }

  function raise(index: number) {
    const next = [...items];
    next.splice(index - 1, 0, ...next.splice(index, 1));
    void save(next, 'Ordem alterada.');
  }

  return (
    <div className="narrow">
      <header className="head"><h1>Séries {data && <span className="muted num">{items.length} de {LIMIT}</span>}</h1></header>
      <Resultado action={action} disabled={locked} idle="A TV mostra o próximo episódio de cada uma. As datas vêm do TVmaze." />
      <ForaDoAr status={status} what="as séries" error={data ? null : error} onRetry={() => void reload()} />
      <Lista content={data} loading={!error} empty="Nenhuma série ainda. Busque abaixo.">
        {items.map((item, index) => (
          <li key={item.id}>
            <span className="grow">{item.name}</span>
            <span className="num muted">{describe(episodes[item.id])}</span>
            <button className="button quiet" disabled={locked || index === 0} aria-label={`Subir ${item.name}`} title="Subir" onClick={() => raise(index)}><Icon of={ArrowUp} /></button>
            <button className="button quiet" disabled={locked || index === items.length - 1} aria-label={`Descer ${item.name}`} title="Descer" onClick={() => raise(index + 1)}><Icon of={ArrowDown} /></button>
            <button className="button quiet" disabled={locked} aria-label={`Remover ${item.name}`} title="Remover" onClick={() => askRemove(item)}><Icon of={Trash2} /></button>
          </li>
        ))}
      </Lista>
      <form className="inline finder" onSubmit={(event) => void search(event)}>
        <input className="input grow" aria-label="Nome da série" placeholder="Buscar série, em inglês funciona melhor" maxLength={80} value={text} onChange={(event) => setText(event.target.value)} />
        <button className="button" disabled={searching || !text.trim()}><Icon of={Search} /> {searching ? 'Buscando' : 'Buscar'}</button>
      </form>
      {found && (
        <ul className="rows">
          {found.length === 0 && <li className="muted">Nada encontrado com esse nome.</li>}
          {found.map((show) => {
            const present = items.some((item) => item.id === show.id);
            return (
              <li key={show.id}>
                <span className="grow">{show.name}</span>
                <span className="muted num">{[show.year, show.channel, show.ended && 'encerrada'].filter(Boolean).join(' · ')}</span>
                <button className="button" disabled={locked || present || items.length >= LIMIT} onClick={() => void add(show)}><Icon of={Plus} /> {present ? 'Na lista' : 'Adicionar'}</button>
              </li>
            );
          })}
        </ul>
      )}
      {found && items.length >= LIMIT && <p className="hint muted">O Luma aceita três séries. Remova uma para adicionar outra.</p>}
      {action.question && <Confirm question={action.question} onClose={() => action.setQuestion(null)} />}
    </div>
  );
}
