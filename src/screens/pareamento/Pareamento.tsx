// Pareamento com a TV: endereço e PIN.
import { useState, type FormEvent } from 'react';
import { asError, core } from '../../lib/core';

type Props = { host: string | null; onPaired: () => void };

export function Pareamento({ host, onPaired }: Props) {
  const [address, setAddress] = useState(host ?? '');
  const [pin, setPin] = useState('');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');

  async function submit(event: FormEvent) {
    event.preventDefault();
    setBusy(true);
    setError('');
    try {
      await core.pair(address, pin);
      onPaired();
    } catch (failure) {
      setError(asError(failure).message);
      setPin('');
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="setup">
      <h1>Parear com a TV</h1>
      <ol>
        <li>Na TV, abra o Luma e entre em Ajustes.</li>
        <li>Vá em Central de Controle e depois em Emparelhamento de dispositivos.</li>
        <li>Escolha Emparelhar um dispositivo e digite abaixo o PIN que aparecer.</li>
      </ol>
      <form onSubmit={submit}>
        <label className="field">
          <span>IP da TV</span>
          <input className="input num" value={address} onChange={(e) => setAddress(e.target.value)} placeholder="192.0.2.10" autoFocus={!host} required />
        </label>
        <label className="field">
          <span>PIN</span>
          <input className="input num" value={pin} onChange={(e) => setPin(e.target.value)} inputMode="numeric" autoComplete="off" autoFocus={Boolean(host)} required />
        </label>
        <p className={error ? 'error' : 'muted'} role="status">
          {error || 'O PIN vale 5 minutos e trava depois de 5 erros.'}
        </p>
        <div>
          <button className="button primary" disabled={busy || !address || !pin}>
            {busy ? 'Pareando' : 'Parear'}
          </button>
        </div>
      </form>
    </div>
  );
}
