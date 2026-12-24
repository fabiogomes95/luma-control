// Pergunta de confirmação. O foco começa em Cancelar.
import { Dialog } from './Dialog';

export type Question = { title: string; text: string; action: string; onAccept: () => void };

export function Confirm({ question, onClose }: { question: Question; onClose: () => void }) {
  return (
    <Dialog title={question.title} onClose={onClose}>
      <p className="muted">{question.text}</p>
      <div className="actions">
        <button className="button" onClick={onClose} autoFocus>Cancelar</button>
        <button className="button primary" onClick={() => { onClose(); question.onAccept(); }}>
          {question.action}
        </button>
      </div>
    </Dialog>
  );
}
