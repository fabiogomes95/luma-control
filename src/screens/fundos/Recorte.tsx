// Recorte 16:9 de uma imagem antes do envio.
import { useEffect, useRef, useState, type PointerEvent } from 'react';
import { Dialog } from '../../components/Dialog';
import { asError, core, type Crop, type Measured, type Source } from '../../lib/core';

type Props = {
  path: string;
  position: string;
  onSend: (crop: Crop) => void;
  onSendAll: () => void;
  onSkip: () => void;
};

const RATIO = 16 / 9;

/** O maior quadro 16:9, no centro da imagem. */
export function centered({ width, height }: Source): Crop {
  const wide = Math.min(1, (height * RATIO) / width);
  return { x: (1 - wide) / 2, y: (1 - (wide * width) / RATIO / height) / 2, width: wide };
}

const clamp = (value: number, max: number) => Math.min(Math.max(value, 0), Math.max(max, 0));

export function Recorte({ path, position, onSend, onSendAll, onSkip }: Props) {
  const [source, setSource] = useState<Source | null>(null);
  const [crop, setCrop] = useState<Crop | null>(null);
  const [measured, setMeasured] = useState<Measured | null>(null);
  const [error, setError] = useState('');
  const drag = useRef<{ x: number; y: number; crop: Crop } | null>(null);

  // Largura máxima do quadro e altura dele, em frações da imagem.
  const widest = source ? Math.min(1, (source.height * RATIO) / source.width) : 1;
  const tall = (width: number) => (source ? (width * source.width) / RATIO / source.height : 1);

  useEffect(() => {
    let active = true;
    core.openImage(path).then(
      (opened) => {
        if (!active) return;
        setSource(opened);
        setCrop(centered(opened));
      },
      (failure) => active && setError(asError(failure).message),
    );
    return () => void (active = false);
  }, [path]);

  useEffect(() => {
    if (!crop) return;
    let active = true;
    const timer = window.setTimeout(() => {
      core.measure(path, crop).then(
        (value) => active && setMeasured(value),
        (failure) => active && setError(asError(failure).message),
      );
    }, 150);
    return () => {
      active = false;
      window.clearTimeout(timer);
    };
  }, [path, crop]);

  function place(next: Crop) {
    setCrop({ width: next.width, x: clamp(next.x, 1 - next.width), y: clamp(next.y, 1 - tall(next.width)) });
  }

  function zoom(width: number) {
    if (!crop) return;
    const middle = { x: crop.x + crop.width / 2, y: crop.y + tall(crop.width) / 2 };
    place({ width, x: middle.x - width / 2, y: middle.y - tall(width) / 2 });
  }

  function move(event: PointerEvent<HTMLDivElement>) {
    const box = event.currentTarget.parentElement?.getBoundingClientRect();
    if (!drag.current || !box) return;
    place({
      width: drag.current.crop.width,
      x: drag.current.crop.x + (event.clientX - drag.current.x) / box.width,
      y: drag.current.crop.y + (event.clientY - drag.current.y) / box.height,
    });
  }

  const percent = (value: number) => `${value * 100}%`;

  return (
    <Dialog title={`Recortar para a TV${position}`} wide onClose={onSkip}>
      <div className="cropper">
        {source && crop ? (
          <div className="canvas">
            <img src={`data:image/jpeg;base64,${source.jpeg}`} alt="" draggable={false} />
            <div
              className="frame"
              style={{ left: percent(crop.x), top: percent(crop.y), width: percent(crop.width), height: percent(tall(crop.width)) }}
              onPointerDown={(event) => {
                event.currentTarget.setPointerCapture(event.pointerId);
                drag.current = { x: event.clientX, y: event.clientY, crop };
              }}
              onPointerMove={move}
              onPointerUp={() => (drag.current = null)}
              onPointerCancel={() => (drag.current = null)}
            />
          </div>
        ) : <span className="muted">{error || 'Abrindo imagem'}</span>}
      </div>
      <div className="crop-facts">
        <p className="black num">{measured ? `${measured.black}% preto` : 'Medindo'}</p>
        <p className="muted">
          {error || (measured?.enlarged ? 'Área menor que 1920 × 1080: a imagem será ampliada.' : 'Quanto mais preto, menos a OLED trabalha.')}
        </p>
      </div>
      <label className="zoom">
        <span>Aproximar</span>
        <input
          type="range" min={0} max={100} disabled={!crop}
          value={crop ? Math.round((1 - crop.width / widest) / 0.75 * 100) : 0}
          onChange={(event) => zoom(widest * (1 - (Number(event.target.value) / 100) * 0.75))}
        />
      </label>
      <div className="actions">
        <button className="button" onClick={onSkip}>{position ? 'Pular esta' : 'Cancelar'}</button>
        {position && <button className="button" onClick={onSendAll}>Enviar todas centralizadas</button>}
        <button className="button primary" disabled={!crop} onClick={() => crop && onSend(crop)}>Enviar para a TV</button>
      </div>
    </Dialog>
  );
}
