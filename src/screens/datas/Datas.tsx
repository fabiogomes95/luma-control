// Tela das datas que aparecem no widget Próximas datas.
import { Pencil, Trash2 } from 'lucide-react';
import { useState, type FormEvent } from 'react';
import { Confirm } from '../../components/Confirm';
import { ForaDoAr } from '../../components/ForaDoAr';
import { Icon } from '../../components/Icon';
import { Lista } from '../../components/Lista';
import { Resultado } from '../../components/Resultado';
import { core, type DateItem, type Status } from '../../lib/core';
import { formatDate } from '../../lib/format';
import { useAction } from '../../lib/useAction';
import { usePolling } from '../../lib/usePolling';

const EMPTY: DateItem = { name: '', date: '', yearly: false };

type Props = { status: Status; refresh: () => Promise<void> };

/** A lista é relida da TV de tempos em tempos: comparar a referência não serve. */
const same = (a: DateItem, b: DateItem) => a.name === b.name && a.date === b.date && a.yearly === b.yearly;

function today() {
  const now = new Date();
  // toISOString usa UTC; o desconto mantém o dia daqui.
  return new Date(now.getTime() - now.getTimezoneOffset() * 60000).toISOString().slice(0, 10);
}

/** 29 de fevereiro vira 1º de março nos anos comuns, como o widget conta na TV. */
function inYear(date: string, year: number) {
  const leap = year % 4 === 0 && (year % 100 !== 0 || year % 400 === 0);
  return `${year}${date.endsWith('-02-29') && !leap ? '-03-01' : date.slice(4)}`;
}

function upcoming(item: DateItem) {
  const now = today();
  if (!item.yearly) return item.date;
  const year = Number(now.slice(0, 4));
  const thisYear = inYear(item.date, year);
  return thisYear >= now ? thisYear : inYear(item.date, year + 1);
}

const past = (item: DateItem) => upcoming(item) < today();

export function Datas({ status, refresh }: Props) {
  const { data, error, refresh: reload } = usePolling(core.dates, 20000);
  const action = useAction(() => Promise.all([refresh(), reload()]));
  const [draft, setDraft] = useState(EMPTY);
  const [editing, setEditing] = useState<DateItem | null>(null);
  const locked = action.busy || status.link !== 'online' || !data;
  const items = [...(data?.items ?? [])].sort((a, b) => Number(past(a)) - Number(past(b)) || upcoming(a).localeCompare(upcoming(b)));

  const save = (next: DateItem[], done: string) => action.run('Testando no Luma e gravando.', done, (untested, force) => core.saveDates(next, data?.revision ?? null, force, untested));

  function stop() {
    setDraft(EMPTY);
    setEditing(null);
  }

  async function submit(event: FormEvent) {
    event.preventDefault();
    const item = { ...draft, name: draft.name.trim() };
    const position = editing ? items.findIndex((old) => same(old, editing)) : -1;
    const next = position < 0 ? [...items, item] : items.with(position, item);
    if (await save(next, editing ? 'Data alterada.' : 'Data adicionada.')) stop();
  }

  function askRemove(item: DateItem) {
    action.setQuestion({
      title: `Remover ${item.name}?`,
      text: 'A data sai da TV. Você pode desfazer depois.',
      action: 'Remover',
      onAccept: () => { stop(); void save(items.filter((other) => other !== item), 'Data removida.'); },
    });
  }

  return (
    <div className="narrow">
      <header className="head"><h1>Datas</h1></header>
      <Resultado action={action} disabled={locked} idle="A TV mostra as três datas mais próximas." />
      <ForaDoAr status={status} what="as datas" error={data ? null : error} onRetry={() => void reload()} />
      <form className="inline adder" onSubmit={(event) => void submit(event)}>
        <input className="input grow" aria-label="Nome da data" placeholder="Nome da data" maxLength={32} required value={draft.name} disabled={locked} onChange={(event) => setDraft({ ...draft, name: event.target.value })} />
        <input className="input num" type="date" aria-label="Dia" min="2000-01-01" max="2099-12-31" required value={draft.date} disabled={locked} onChange={(event) => setDraft({ ...draft, date: event.target.value })} />
        <label className="check"><input type="checkbox" checked={draft.yearly} disabled={locked} onChange={() => setDraft({ ...draft, yearly: !draft.yearly })} /> Todo ano</label>
        {editing && <button type="button" className="button" onClick={stop}>Cancelar</button>}
        <button className="button primary" disabled={locked || !draft.name.trim() || !draft.date}>{editing ? 'Salvar' : 'Adicionar'}</button>
      </form>
      <Lista content={data} loading={!error} empty="Nenhuma data ainda.">
        {items.map((item, index) => (
          <li key={`${item.name}-${item.date}-${index}`}>
            <span className="grow">{item.name}</span>
            {past(item) && <span className="muted">Já passou</span>}
            {item.yearly && <span className="muted">Todo ano</span>}
            <span className="num">{formatDate(upcoming(item))}</span>
            <button className="button quiet" disabled={locked} aria-label={`Editar ${item.name}`} title="Editar" onClick={() => { setDraft(item); setEditing(item); }}><Icon of={Pencil} /></button>
            <button className="button quiet" disabled={locked} aria-label={`Remover ${item.name}`} title="Remover" onClick={() => askRemove(item)}><Icon of={Trash2} /></button>
          </li>
        ))}
      </Lista>
      {action.question && <Confirm question={action.question} onClose={() => action.setQuestion(null)} />}
    </div>
  );
}
