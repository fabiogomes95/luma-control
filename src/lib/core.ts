import { invoke } from '@tauri-apps/api/core';

export type Link = 'not_configured' | 'offline' | 'luma_closed' | 'not_paired' | 'online';
export type Rotation = { enabled: boolean; minutes: number | null };
export type Glasshouse =
  | { state: 'ready'; memory: { available_mb: number; total_mb: number } }
  | { state: 'no_token' | 'token_refused' | 'stopped' };
export type Status = {
  link: Link;
  host: string | null;
  version: { number: string; tested: boolean } | null;
  rotation: Rotation | null;
  greeting: string | null;
  glasshouse: Glasshouse | null;
};
export type Preview = { key: string; on_screen: boolean; jpeg: string };
export type HistoryEntry = {
  id: number;
  at: number;
  state: 'pending' | 'applied' | 'undone';
  change:
    | { kind: 'rotation'; before: Rotation; after: Rotation }
    | { kind: 'background_added' }
    | { kind: 'backgrounds_removed'; ids: string[] }
    | { kind: 'greeting'; before: string; after: string };
};
export type Wallpaper = { id: string; name: string; current: boolean; removable: boolean; black: number | null };
export type Gallery = { items: Wallpaper[]; photos: number; limit: number; missing_copies: number };
export type Crop = { x: number; y: number; width: number };
export type Source = { width: number; height: number; jpeg: string };
export type Measured = { black: number; enlarged: boolean };
export type OpenApp = { id: string; title: string };
export type Closable = { apps: OpenApp[]; available_mb: number };
export type Freed = { closed: number; remaining: number; before_mb: number; after_mb: number };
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
  gallery: () => invoke<Gallery>('gallery'),
  thumbnail: (id: string) => invoke<string>('thumbnail', { id }),
  copyOriginals: () => invoke<void>('copy_originals'),
  openImage: (path: string) => invoke<Source>('open_image', { path }),
  measure: (path: string, crop: Crop) => invoke<Measured>('measure', { path, crop }),
  addBackground: (path: string, crop: Crop, acceptUntested: boolean) =>
    invoke<void>('add_background', { path, crop, acceptUntested }),
  removeBackgrounds: (ids: string[], acceptUntested: boolean) =>
    invoke<void>('remove_backgrounds', { ids, acceptUntested }),
  setGreeting: (name: string, acceptUntested: boolean) =>
    invoke<void>('set_greeting', { name, acceptUntested }),
  closableApps: () => invoke<Closable>('closable_apps'),
  closeApps: (ids: string[]) => invoke<Freed>('close_apps', { ids }),
  undo: (id: number, force: boolean, acceptUntested: boolean) =>
    invoke<void>('undo', { id, force, acceptUntested }),
};
