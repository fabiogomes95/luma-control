import { getCurrentWebview } from '@tauri-apps/api/webview';
import { open } from '@tauri-apps/plugin-dialog';
import { ImagePlus, Trash2, Undo2 } from 'lucide-react';
import { useEffect, useState } from 'react';
import { Confirm } from '../../components/Confirm';
import { Icon } from '../../components/Icon';
import { Notice } from '../../components/Notice';
import { Rodizio } from '../../components/Rodizio';
import { asError, core, type Crop, type Status, type Wallpaper } from '../../lib/core';
import { usePolling } from '../../lib/usePolling';
import { useWriter } from '../../lib/useWriter';
import { Miniatura } from './Miniatura';
import { centered, Recorte } from './Recorte';

const IMAGE = /\.(jpe?g|png|webp)$/i;

type Props = { status: Status; refresh: () => Promise<void> };

export function Fundos({ status, refresh }: Props) {
  const online = status.link === 'online';
  const { data: gallery, error, refresh: reload } = usePolling(core.gallery, 20000);
  const { busy, message, setMessage, question, setQuestion, write } = useWriter(() => Promise.all([refresh(), reload()]));
  const [queue, setQueue] = useState<string[]>([]);
  const [total, setTotal] = useState(0);
  const [hovering, setHovering] = useState(false);
  const [activity, setActivity] = useState('');
  const [last, setLast] = useState<{ id: number; text: string } | null>(null);
  const [copy, setCopy] = useState<'idle' | 'running' | 'failed'>('idle');

  function add(paths: string[]) {
    const images = paths.filter((file) => IMAGE.test(file));
    if (images.length < paths.length) setMessage('Só imagens JPEG, PNG ou WebP entram. O resto foi ignorado.');
    setQueue((current) => [...current, ...images]);
    setTotal((current) => current + images.length);
  }

  useEffect(() => {
    let active = true;
    let stop: (() => void) | undefined;
    void getCurrentWebview()
      .onDragDropEvent(({ payload }) => {
        if (payload.type === 'enter' || payload.type === 'over') setHovering(true);
        else setHovering(false);
        if (payload.type === 'drop') add(payload.paths);
      })
      .then((unlisten) => {
        if (active) stop = unlisten;
        else unlisten();
      });
    return () => {
      active = false;
      stop?.();
    };
  }, []);

  async function makeCopies() {
    setCopy('running');
    try {
      await core.copyOriginals();
      setCopy('idle');
    } catch {
      setCopy('failed');
    }
    await reload();
  }

  const missing = gallery?.missing_copies ?? 0;
  useEffect(() => {
    if (online && missing > 0 && copy === 'idle') void makeCopies();
  }, [online, missing]);

  async function run(doing: string, done: string, send: (untested: boolean) => Promise<void>) {
    setActivity(doing);
    setLast(null);
    const ok = await write(async (_, untested) => {
      await send(untested);
      const entry = (await core.history())[0];
      if (entry) setLast({ id: entry.id, text: done });
    });
    setActivity('');
    return ok;
  }

  function next() {
    setQueue((current) => {
      if (current.length <= 1) setTotal(0);
      return current.slice(1);
    });
  }

  async function send(path: string, crop: Crop) {
    next();
    await run('Enviando o fundo. A TV leva alguns segundos para preparar a imagem.', 'Fundo enviado.', (untested) => core.addBackground(path, crop, untested));
  }

  async function sendAll() {
    const paths = queue;
    setQueue([]);
    setTotal(0);
    for (const [index, path] of paths.entries()) {
      const done = await run(`Enviando ${index + 1} de ${paths.length}. Cada imagem leva alguns segundos.`, index ? `${index + 1} fundos enviados.` : 'Fundo enviado.', async (untested) =>
        core.addBackground(path, centered(await core.openImage(path)), untested));
      if (!done) return;
    }
  }

  function askRemoveAll(items: Wallpaper[]) {
    setQuestion({
      title: `Remover ${items.length} fundos da TV?`,
      text: 'Todas as suas imagens saem da galeria. As cópias ficam neste computador, e um Desfazer traz todas de volta.',
      action: 'Remover todos',
      onAccept: () => void run('Removendo os fundos.', 'Fundos removidos.', (untested) => core.removeBackgrounds(items.map((item) => item.id), untested)),
    });
  }

  function askRemove(item: Wallpaper) {
    setQuestion({
      title: 'Remover este fundo da TV?',
      text: 'Ele sai da galeria e do rodízio. A cópia fica neste computador, e você pode desfazer.',
      action: 'Remover',
      onAccept: () => void run('Removendo o fundo.', 'Fundo removido.', (untested) => core.removeBackgrounds([item.id], untested)),
    });
  }

  async function choose() {
    try {
      const picked = await open({ multiple: true, title: 'Escolher fundos', filters: [{ name: 'Imagens', extensions: ['jpg', 'jpeg', 'png', 'webp'] }] });
      if (picked) add(picked);
    } catch (failure) {
      setMessage(asError(failure).message);
    }
  }

  const locked = busy || !online;
  const current = queue[0];
  const photos = gallery?.items.filter((item) => item.removable) ?? [];

  return (
    <>
      <header className="head">
        <h1>Fundos {gallery && <span className="muted num">{gallery.photos} de {gallery.limit}</span>}</h1>
        <div className="tools">
          <Rodizio rotation={status.rotation} disabled={locked} onChange={(rotation) => void run('Gravando o rodízio.', 'Rodízio alterado.', (untested) => core.setRotation(rotation, untested))} />
          <button className="button" disabled={locked || copy === 'running' || photos.length === 0} onClick={() => askRemoveAll(photos)}><Icon of={Trash2} /> Remover todos</button>
          <button className="button primary" disabled={locked} onClick={() => void choose()}><Icon of={ImagePlus} /> Adicionar imagens</button>
        </div>
      </header>
      <div className="outcome" role="status">
        {message ? <p className="error">{message}</p>
          : activity ? <p className="muted">{activity}</p>
          : last ? <><p>{last.text}</p><button className="button quiet" disabled={locked} onClick={() => { const { id } = last; setLast(null); void write((force, untested) => core.undo(id, force, untested)); }}><Icon of={Undo2} /> Desfazer</button></>
          : <p className="muted">{hovering ? 'Solte as imagens para recortar.' : 'Arraste imagens para cá ou use o botão.'}</p>}
      </div>
      {(!online || copy === 'failed' || (error && !gallery)) && (
        <div className="notices">
          {!online && <Notice>{status.link === 'luma_closed' ? 'O Luma não está aberto. Ligue a TV ou aperte Home no controle para mudar os fundos.' : 'A TV está fora do ar. A galeria volta a responder quando ela ligar.'}</Notice>}
          {online && copy === 'failed' && (
            <Notice action={<button className="button" onClick={() => void makeCopies()}>Tentar de novo</button>}>
              Faltam cópias de {missing} fundos porque o SSH da TV não respondeu. Sem a cópia, o app não remove.
            </Notice>
          )}
          {online && error && !gallery && <Notice action={<button className="button" onClick={() => void reload()}>Tentar de novo</button>}>{error.message}</Notice>}
        </div>
      )}
      <ul className={hovering ? 'gallery hovering' : 'gallery'}>
        {!gallery && !error && Array.from({ length: 6 }, (_, index) => <li key={index} className="wallpaper"><div className="thumb" /><div className="row muted">Carregando</div></li>)}
        {gallery?.items.map((item) => <Miniatura key={item.id} item={item} disabled={locked || copy === 'running'} onRemove={() => askRemove(item)} />)}
      </ul>
      {gallery?.photos === 0 && <p className="muted">Nenhum fundo seu na TV ainda.</p>}
      {gallery?.items.some((item) => !item.removable) && (
        <p className="footnote muted">O fundo padrão só sai pela TV: Ajustes, Plano de fundo, segure OK sobre ele e apague.</p>
      )}
      {current && !busy && !question && (
        <Recorte key={`${current}-${queue.length}`} path={current} position={total > 1 ? `, ${total - queue.length + 1} de ${total}` : ''} onSend={(crop) => void send(current, crop)} onSendAll={() => void sendAll()} onSkip={next} />
      )}
      {question && <Confirm question={question} onClose={() => setQuestion(null)} />}
    </>
  );
}
