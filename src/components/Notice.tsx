// Aviso em destaque, com ação opcional.
import { TriangleAlert } from 'lucide-react';
import type { ReactNode } from 'react';
import { Icon } from './Icon';

export function Notice({ children, action }: { children: ReactNode; action?: ReactNode }) {
  return (
    <div className="notice" role="status">
      <Icon of={TriangleAlert} />
      <p>{children}</p>
      {action}
    </div>
  );
}
