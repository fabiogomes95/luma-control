// Nome usado na saudação da TV.
import { useEffect, useState, type FormEvent } from 'react';

type Props = { name: string | null; disabled: boolean; onSave: (name: string) => void };

export function Saudacao({ name, disabled, onSave }: Props) {
  const [text, setText] = useState(name ?? '');
  useEffect(() => setText(name ?? ''), [name]);

  function submit(event: FormEvent) {
    event.preventDefault();
    onSave(text.trim());
  }

  return (
    <section>
      <h2 id="saudacao">Nome na saudação</h2>
      <form className="inline" onSubmit={submit}>
        <input className="input" aria-labelledby="saudacao" value={text} maxLength={24} placeholder="Sem nome" disabled={disabled || name === null} onChange={(event) => setText(event.target.value)} />
        <button className="button" disabled={disabled || name === null || text.trim() === name}>Salvar</button>
      </form>
      <p className="hint muted">Na TV: Bom dia{text.trim() && `, ${text.trim()}`}.</p>
    </section>
  );
}
