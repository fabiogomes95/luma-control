// Miniatura de um fundo. As já carregadas ficam na memória enquanto o app está aberto.
import { Trash2 } from 'lucide-react';
import { useEffect, useState } from 'react';
import { Icon } from '../../components/Icon';
import { core, type Wallpaper } from '../../lib/core';

const loaded = new Map<string, string>();

type Props = { item: Wallpaper; disabled: boolean; onRemove: () => void };

export function Miniatura({ item, disabled, onRemove }: Props) {
  const [image, setImage] = useState(loaded.get(item.id) ?? '');
  const [failed, setFailed] = useState(false);

  useEffect(() => {
    if (loaded.has(item.id)) return;
    let active = true;
    core.thumbnail(item.id).then(
      (jpeg) => {
        loaded.set(item.id, jpeg);
        if (active) setImage(jpeg);
      },
      () => active && setFailed(true),
    );
    return () => void (active = false);
  }, [item.id]);

  return (
    <li className="wallpaper">
      <div className={item.current ? 'thumb current' : 'thumb'}>
        {image ? <img src={`data:image/jpeg;base64,${image}`} alt={item.name || 'Fundo enviado por você'} /> : failed && 'Sem imagem'}
      </div>
      <div className="row">
        <p>
          <span className="num">{item.removable ? (item.black === null ? 'Preto não medido' : `${item.black}% preto`) : 'Padrão do Luma'}</span>
          {item.current && <span className="muted"> · na TV agora</span>}
        </p>
        {item.removable && (
          <button className="button quiet" disabled={disabled} onClick={onRemove}><Icon of={Trash2} /> Remover</button>
        )}
      </div>
    </li>
  );
}
