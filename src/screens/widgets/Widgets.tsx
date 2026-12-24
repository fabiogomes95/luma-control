// Grade dos widgets da TV: ligar, mover com o mouse ou com as setas.
import { useState, type DragEvent, type KeyboardEvent } from 'react';
import { Confirm } from '../../components/Confirm';
import { ForaDoAr } from '../../components/ForaDoAr';
import { Resultado } from '../../components/Resultado';
import { core, type Status, type Target, type Widget } from '../../lib/core';
import { widgetLabel } from '../../lib/format';
import { useAction } from '../../lib/useAction';
import { usePolling } from '../../lib/usePolling';
import { Clima } from './Clima';

const COLUMNS = 6;
const ROWS = 4;
const STEPS: Record<string, [number, number]> = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] };

type Props = { status: Status; refresh: () => Promise<void> };

const keyOf = (widget: Widget) => JSON.stringify(widget.id);
const label = (widget: Widget) => widgetLabel(widget.id, widget.name);

export function Widgets({ status, refresh }: Props) {
  const { data: widgets, error, refresh: reload } = usePolling(core.widgets, 15000);
  const action = useAction(() => Promise.all([refresh(), reload()]));
  const [dragged, setDragged] = useState<{ key: string; dx: number; dy: number } | null>(null);
  const [spot, setSpot] = useState<{ column: number; row: number } | null>(null);
  const [selected, setSelected] = useState<string | null>(null);
  const locked = action.busy || status.link !== 'online';
  const moving = widgets?.find((widget) => keyOf(widget) === dragged?.key);

  function arrange(widget: Widget, target: Target) {
    const name = label(widget);
    const done = target.to === 'hidden' ? `${name} desligado.` : widget.place.present ? `${name} movido.` : `${name} ligado.`;
    void action.run('Gravando na TV.', done, (untested) => core.arrangeWidget(widget.id, target, untested));
  }

  function fits(widget: Widget, column: number, row: number) {
    if (column < 0 || row < 0 || column + widget.width > COLUMNS || row + widget.height > ROWS) return false;
    return !widgets?.some(({ id, place, width, height }) =>
      place.present && JSON.stringify(id) !== keyOf(widget) &&
      column < place.column + width && place.column < column + widget.width &&
      row < place.row + height && place.row < row + widget.height);
  }

  function grab(event: DragEvent, widget: Widget) {
    const box = event.currentTarget.getBoundingClientRect();
    const inGrid = widget.place.present;
    event.dataTransfer.effectAllowed = 'move';
    event.dataTransfer.setData('text/plain', label(widget));
    // Guarda por qual célula o widget foi pego, para ele não pular sob o cursor.
    setDragged({
      key: keyOf(widget),
      dx: inGrid ? Math.floor(((event.clientX - box.left) / box.width) * widget.width) : 0,
      dy: inGrid ? Math.floor(((event.clientY - box.top) / box.height) * widget.height) : 0,
    });
  }

  function over(event: DragEvent) {
    if (!dragged) return;
    event.preventDefault();
    const box = event.currentTarget.getBoundingClientRect();
    const column = Math.floor(((event.clientX - box.left) / box.width) * COLUMNS) - dragged.dx;
    const row = Math.floor(((event.clientY - box.top) / box.height) * ROWS) - dragged.dy;
    if (spot?.column !== column || spot.row !== row) setSpot({ column, row });
  }

  function release() {
    setDragged(null);
    setSpot(null);
  }

  function drop(event: DragEvent) {
    event.preventDefault();
    if (moving && spot && fits(moving, spot.column, spot.row)) arrange(moving, { to: 'at', ...spot });
    release();
  }

  function step(event: KeyboardEvent, widget: Widget) {
    const delta = STEPS[event.key];
    if (!delta || locked) return;
    event.preventDefault();
    const column = widget.place.column + delta[0];
    const row = widget.place.row + delta[1];
    if (fits(widget, column, row)) arrange(widget, { to: 'at', column, row });
  }

  const area = (column: number, row: number, widget: Widget) => ({
    gridColumn: `${column + 1} / span ${widget.width}`,
    gridRow: `${row + 1} / span ${widget.height}`,
  });
  const current = widgets?.find((widget) => keyOf(widget) === selected);
  const allowed = moving && spot && fits(moving, spot.column, spot.row);

  return (
    <>
      <header className="head"><h1>Widgets</h1></header>
      <Resultado action={action} disabled={locked} idle="Arraste para mover, ou selecione e use as setas do teclado." />
      <ForaDoAr status={status} what="os widgets" error={widgets ? null : error} onRetry={() => void reload()} />
      <div className="board">
        <div className="grid" aria-busy={!widgets} onDragOver={over} onDrop={drop} onDragLeave={(event) => { if (!event.currentTarget.contains(event.relatedTarget as Node | null)) setSpot(null); }}>
          {Array.from({ length: COLUMNS * ROWS }, (_, cell) => <i key={cell} style={{ gridColumn: (cell % COLUMNS) + 1, gridRow: Math.floor(cell / COLUMNS) + 1 }} />)}
          {allowed && <b className="landing" style={area(spot.column, spot.row, moving)} />}
          {widgets?.filter((widget) => widget.place.present).map((widget) => (
            <button key={keyOf(widget)} className="tile" style={area(widget.place.column, widget.place.row, widget)} draggable={!locked} aria-pressed={keyOf(widget) === selected}
              onClick={() => setSelected(keyOf(widget))} onKeyDown={(event) => step(event, widget)} onDragStart={(event) => grab(event, widget)} onDragEnd={release}>
              {label(widget)}
            </button>
          ))}
        </div>
        <ul className="rows">
          {!widgets && !error && <li className="muted">Carregando</li>}
          {widgets?.map((widget) => (
            <li key={keyOf(widget)}>
              <span className="grow">{label(widget)}</span>
              <span className="muted num">{widget.width} × {widget.height}</span>
              <label className="switch">
                <input type="checkbox" role="switch" checked={widget.place.present} disabled={locked} aria-label={`${label(widget)} na tela`} onChange={() => arrange(widget, widget.place.present ? { to: 'hidden' } : { to: 'anywhere' })} />
              </label>
            </li>
          ))}
        </ul>
      </div>
      {current?.weather && <Clima key={keyOf(current)} name={label(current)} weather={current.weather} disabled={locked} onSave={(weather) => void action.run('Gravando na TV.', 'Aparência alterada.', (untested) => core.setWeather(current.id, weather, untested))} />}
      {current && !current.weather && (
        <p className="footnote muted">
          {current.name === 'Próximas datas' ? 'O conteúdo deste widget fica na tela Datas.'
            : current.name === 'Próximos episódios' ? 'O conteúdo deste widget fica na tela Séries.'
            : current.id === 'greeting' ? 'O nome da saudação fica na tela Início.'
            : 'O conteúdo deste widget se edita na página do Luma.'}
        </p>
      )}
      {action.question && <Confirm question={action.question} onClose={() => action.setQuestion(null)} />}
    </>
  );
}
