// Janela de diálogo sobre o elemento <dialog> do navegador, que já cuida do foco e do Esc.
import { useEffect, useRef, type ReactNode } from 'react';

type Props = { title: string; children: ReactNode; onClose: () => void; wide?: boolean };

export function Dialog({ title, children, onClose, wide = false }: Props) {
  const ref = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    ref.current?.showModal();
  }, []);
  return (
    <dialog ref={ref} className={wide ? 'wide' : ''} onClose={onClose} aria-label={title}>
      <h1>{title}</h1>
      {children}
    </dialog>
  );
}
