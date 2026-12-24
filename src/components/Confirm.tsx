// Pergunta de confirmação. O foco começa em Cancelar.
import { Dialog } from './Dialog';

export type Question = { title: string; text: string; action: string; onAccept: () => void; onCancel?: () => void };

export function Confirm({ question, onClose }: { question: Question; onClose: () => void }) {
  const cancel = () => { onClose(); question.onCancel?.(); };
  return (
    <Dialog title={question.title} onClose={cancel}>
      <p className="muted">{question.text}</p>
      <div className="actions">
        <button className="button" onClick={cancel} autoFocus>Cancelar</button>
        <button className="button primary" onClick={() => { onClose(); question.onAccept(); }}>
          {question.action}
        </button>
      </div>
    </Dialog>
  );
}
