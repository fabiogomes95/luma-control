// Textos de datas, números, intervalos e mudanças do histórico.
import type { HistoryEntry, Rotation, WidgetId } from './core';

const when = new Intl.DateTimeFormat('pt-BR', { day: '2-digit', month: '2-digit', hour: '2-digit', minute: '2-digit' });
const whole = new Intl.NumberFormat('pt-BR');

export const formatWhen = (seconds: number) => when.format(seconds * 1000).replace(',', '');
export const formatNumber = (value: number) => whole.format(value);

export function formatInterval(minutes: number): string {
  if (minutes < 60) return `${minutes} min`;
  return `${minutes / 60} h`;
}

const formatRotation = (rotation: Rotation) =>
  !rotation.enabled ? 'desligado' : rotation.minutes === null ? 'ligado' : formatInterval(rotation.minutes);

const calendar = new Intl.DateTimeFormat('pt-BR', { day: '2-digit', month: '2-digit', year: 'numeric', timeZone: 'UTC' });
/** Recebe `AAAA-MM-DD`. */
export const formatDate = (date: string) => calendar.format(new Date(`${date}T00:00:00Z`));

const KINDS: Record<string, string> = {
  greeting: 'Saudação', weather: 'Clima', crypto: 'Cripto', stocks: 'Ações',
  extra_weather: 'Clima', extra_crypto: 'Cripto', extra_stocks: 'Ações', shortcut: 'Atalho', lua: 'Personalizado',
};

export function widgetLabel(id: WidgetId, name: string | null): string {
  if (name) return name;
  if (typeof id === 'string') return KINDS[id] ?? 'Widget';
  const [kind = '', index = 0] = Object.entries(id)[0] ?? [];
  return `${KINDS[kind] ?? 'Widget'} ${index + (kind.startsWith('extra') ? 2 : 1)}`;
}

export function formatChange(change: HistoryEntry['change']): string {
  switch (change.kind) {
    case 'rotation': return `Rodízio de fundos: ${formatRotation(change.before)} para ${formatRotation(change.after)}`;
    case 'background_added': return 'Fundo adicionado';
    case 'backgrounds_removed': return change.ids.length === 1 ? 'Fundo removido' : `${change.ids.length} fundos removidos`;
    case 'greeting': return `Nome na saudação: ${change.before || 'nenhum'} para ${change.after || 'nenhum'}`;
    case 'widget_placed': {
      const action = !change.after.present ? 'desligado' : change.before.present ? 'movido' : 'ligado';
      return `Widget ${widgetLabel(change.widget, change.name)} ${action}`;
    }
    case 'widget_weather': return `Aparência do widget ${widgetLabel(change.widget, null)}`;
    case 'content': {
      const list = change.topic === 'dates' ? 'Lista de datas' : 'Lista de séries';
      return `${list} ${change.before ? 'alterada' : 'criada'}`;
    }
  }
}
