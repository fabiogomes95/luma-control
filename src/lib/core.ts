import { invoke } from '@tauri-apps/api/core';

export type Link = 'not_configured' | 'offline' | 'not_paired' | 'online';
export type Rotation = { enabled: boolean; minutes: number | null };
export type Glasshouse =
  | { state: 'ready'; memory: { available_mb: number; total_mb: number } }
  | { state: 'no_token' | 'token_refused' | 'stopped' };
export type Status = {
  link: Link;
  host: string | null;
  version: { number: string; tested: boolean } | null;
  rotation: Rotation | null;
  glasshouse: Glasshouse | null;
};
export type Preview = { key: string; on_screen: boolean; jpeg: string };
export type HistoryEntry = {
  id: number;
  at: number;
  state: 'pending' | 'applied' | 'undone';
  change: { kind: 'rotation'; before: Rotation; after: Rotation };
};
export type CoreError = { code: string; message: string };

export function asError(error: unknown): CoreError {
  if (typeof error === 'object' && error !== null && 'code' in error && 'message' in error) {
    return { code: String(error.code), message: String(error.message) };
  }
  return { code: 'unknown', message: 'Algo falhou dentro do app. Tente de novo.' };
}

export const core = {
  status: () => invoke<Status>('status'),
  checkSsh: () => invoke<'ready' | 'unavailable'>('check_ssh'),
  pair: (host: string, pin: string) => invoke<void>('pair', { host, pin }),
  discover: () => invoke<string[]>('discover'),
  moveTo: (host: string) => invoke<void>('move_to', { host }),
  setGlasshouseToken: (token: string) => invoke<void>('set_glasshouse_token', { token }),
  preview: (known: string | null) => invoke<Preview | null>('preview', { known }),
  history: () => invoke<HistoryEntry[]>('history'),
  setRotation: (rotation: Rotation, acceptUntested: boolean) =>
    invoke<void>('set_rotation', { rotation, acceptUntested }),
  undo: (id: number, force: boolean, acceptUntested: boolean) =>
    invoke<void>('undo', { id, force, acceptUntested }),
};
