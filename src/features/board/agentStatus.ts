import { useEffect } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { create } from 'zustand';
import type { AgentEntry, AgentStatus, Revisions } from '../../lib/bindings';
import { useAppStore } from '../../lib/store';
import { boardSession } from './persistence';

/**
 * Spec 0140: what the owner's assistant says about each activity (Memory
 * layer, ADR 0028). Written by the CLI; the app only shows, opens and clears.
 */
type State = { entries: Record<string, AgentEntry | undefined>; revision: number | null };

export const useAgentStatus = create<State>(() => ({ entries: {}, revision: null }));

function apply(status: AgentStatus) {
  useAgentStatus.setState({
    entries: status.entries,
    revision: status.revision,
  });
}

export async function loadAgentStatus() {
  apply(await invoke<AgentStatus>('board_agents_load'));
}

export async function clearAgentStatus(noteId: string) {
  apply(await invoke<AgentStatus>('board_agents_clear', { noteId }));
}

export function openAgentLink(noteId: string, target: 'thread' | 'pr') {
  return invoke<void>('board_agents_open', { noteId, target });
}

export const SYNC_INTERVAL_MS = 5000;

/** One check: reload what another writer (the CLI) changed, never over unsaved edits. */
export async function syncExternalChanges() {
  const revisions = await invoke<Revisions>('board_revisions');
  if (revisions.agents !== useAgentStatus.getState().revision) await loadAgentStatus();
  const board = boardSession.get();
  if (board && revisions.board > board.revision && !boardSession.dirty()) {
    // New cards point at notes the app has not listed yet.
    await useAppStore.getState().loadNotes();
    await boardSession.reloadSaved();
  }
}

/** Keeps the board and the assistant status fresh while a view that shows them is open. */
export function useExternalBoardSync() {
  useEffect(() => {
    let active = true;
    const tick = () => {
      if (active) void syncExternalChanges().catch(() => undefined);
    };
    tick();
    const timer = setInterval(tick, SYNC_INTERVAL_MS);
    return () => {
      active = false;
      clearInterval(timer);
    };
  }, []);
}
