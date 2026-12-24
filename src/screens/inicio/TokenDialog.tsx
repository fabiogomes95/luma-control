// Pede o token de leitura do Glasshouse, usado para medir a memória da TV.
import { useState, type FormEvent } from 'react';
import { Dialog } from '../../components/Dialog';
import { asError, core } from '../../lib/core';

export function TokenDialog({ onClose, onSaved }: { onClose: () => void; onSaved: () => void }) {
  const [token, setToken] = useState('');
  const [error, setError] = useState('');
  const [busy, setBusy] = useState(false);

  async function submit(event: FormEvent) {
    event.preventDefault();
    setBusy(true);
    try {
      await core.setGlasshouseToken(token);
      onSaved();
      onClose();
    } catch (failure) {
      setError(asError(failure).message);
      setBusy(false);
    }
  }

  return (
    <Dialog title="Token de leitura do Glasshouse" onClose={onClose}>
      <form onSubmit={submit}>
        <label className="field">
          <span className="muted">Use o token só de leitura (readToken), não o principal. Ele fica no chaveiro.</span>
          <input className="input" type="password" value={token} onChange={(e) => setToken(e.target.value)} autoFocus />
        </label>
        <p className="error" role="status">{error}</p>
        <div className="actions">
          <button type="button" className="button" onClick={onClose}>Cancelar</button>
          <button className="button primary" disabled={busy || !token}>Salvar</button>
        </div>
      </form>
    </Dialog>
  );
}
