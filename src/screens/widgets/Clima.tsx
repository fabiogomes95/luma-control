// Opções do widget de clima.
import type { Weather } from '../../lib/core';

const STYLES = [['one_line', 'Uma linha'], ['compact', 'Compacto'], ['standard', 'Completo'], ['no_icon', 'Completo sem ícone']] as const;

type Props = { name: string; weather: Weather; disabled: boolean; onSave: (weather: Weather) => void };

export function Clima({ name, weather, disabled, onSave }: Props) {
  return (
    <section className="options">
      <h2>{name}</h2>
      <div className="inline">
        <select className="input" aria-label="Formato" value={weather.style} disabled={disabled} onChange={(event) => onSave({ ...weather, style: event.target.value })}>
          {STYLES.map(([value, text]) => <option key={value} value={value}>{text}</option>)}
        </select>
        <select className="input" aria-label="Unidade" value={weather.unit} disabled={disabled} onChange={(event) => onSave({ ...weather, unit: event.target.value })}>
          <option value="celsius">Celsius</option>
          <option value="fahrenheit">Fahrenheit</option>
        </select>
        <label className="check"><input type="checkbox" checked={weather.show_location} disabled={disabled} onChange={() => onSave({ ...weather, show_location: !weather.show_location })} /> Cidade</label>
        <label className="check"><input type="checkbox" checked={weather.show_icon} disabled={disabled} onChange={() => onSave({ ...weather, show_icon: !weather.show_icon })} /> Ícone</label>
      </div>
      <p className="hint muted">A cidade se escolhe na TV ou na página do Luma.</p>
    </section>
  );
}
