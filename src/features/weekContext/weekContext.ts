import { invoke } from '@tauri-apps/api/core';

export type WeekContextStatus = { offered: boolean; modelTarget: string | null };
export type ModelExtraction = {
  activities: { title: string; owner: string | null; due: string | null; context: string | null }[];
  people: string[];
};

/** Spec 0138 backend: the offered flag and the opt-in model pass (ADR 0027). */
export const weekContext = {
  status: () => invoke<WeekContextStatus>('week_context_status'),
  markOffered: () => invoke<void>('week_context_mark_offered'),
  modelExtract: (text: string, today: string) =>
    invoke<ModelExtraction>('week_context_model_extract', { text, today }),
};

/** `.md`, `.markdown` and `.txt` up to 1 MB: the formats the app can read. */
export const ACCEPTED = ['.md', '.markdown', '.txt'];
export const MAX_FILE_BYTES = 1_000_000;

export function acceptsFile(file: { name: string; size: number }): 'ok' | 'type' | 'size' {
  const name = file.name.toLowerCase();
  if (!ACCEPTED.some((extension) => name.endsWith(extension))) return 'type';
  return file.size > MAX_FILE_BYTES ? 'size' : 'ok';
}

export const WEEK_ROUTE = '/week';
/** Opens the step from places rendered outside the router's reach (Ajustes, Hoje). */
export const OPEN_WEEK_EVENT = 'coxinha:open-week';
export const openWeekContext = () => window.dispatchEvent(new Event(OPEN_WEEK_EVENT));
