import type { Rotation } from './core';

const when = new Intl.DateTimeFormat('pt-BR', { day: '2-digit', month: '2-digit', hour: '2-digit', minute: '2-digit' });
const whole = new Intl.NumberFormat('pt-BR');

export const formatWhen = (seconds: number) => when.format(seconds * 1000).replace(',', '');
export const formatNumber = (value: number) => whole.format(value);

export function formatInterval(minutes: number): string {
  if (minutes < 60) return `${minutes} min`;
  return `${minutes / 60} h`;
}

export const formatRotation = (rotation: Rotation) =>
  !rotation.enabled ? 'desligado' : rotation.minutes === null ? 'ligado' : formatInterval(rotation.minutes);
