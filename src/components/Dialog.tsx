import { useEffect, useRef, type ReactNode } from 'react';

type Props = { title: string; children: ReactNode; onClose: () => void };

export function Dialog({ title, children, onClose }: Props) {
  const ref = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    ref.current?.showModal();
  }, []);
  return (
    <dialog ref={ref} onClose={onClose} aria-label={title}>
      <h1>{title}</h1>
      {children}
    </dialog>
  );
}
