import { expect, it, vi } from 'vitest';

const invoke = vi.hoisted(() => vi.fn());
const loadNotes = vi.hoisted(() => vi.fn());
vi.mock('@tauri-apps/api/core', () => ({ invoke }));
vi.mock('../../lib/store', () => ({ useAppStore: { getState: () => ({ loadNotes }) } }));

async function setup(revisions: { board: number; agents: number }) {
  vi.resetModules();
  invoke.mockReset();
  loadNotes.mockReset();
  const { emptyBoard } = await import('./model');
  const saved = { ...emptyBoard(), revision: 3 };
  const external = { ...saved, revision: revisions.board };
  const status = { version: 1, revision: revisions.agents, entries: {} };
  invoke.mockImplementation(async (command: string) => {
    if (command === 'board_load') return saved;
    if (command === 'board_revisions') return revisions;
    if (command === 'board_agents_load') return status;
    throw new Error(command);
  });
  const { boardSession } = await import('./persistence');
  await boardSession.load();
  invoke.mockClear();
  invoke.mockImplementation(async (command: string) => {
    if (command === 'board_load') return external;
    if (command === 'board_revisions') return revisions;
    if (command === 'board_agents_load') return status;
    throw new Error(command);
  });
  const sync = await import('./agentStatus');
  return { boardSession, ...sync, saved };
}

it('reloads the board and the status another writer changed', async () => {
  const { boardSession, syncExternalChanges, useAgentStatus } = await setup({
    board: 4,
    agents: 2,
  });
  await syncExternalChanges();
  expect(useAgentStatus.getState().revision).toBe(2);
  expect(boardSession.get()?.revision).toBe(4);
  expect(loadNotes).toHaveBeenCalled();
});

it('never replaces unsaved edits with the external board', async () => {
  const { boardSession, syncExternalChanges, saved } = await setup({ board: 4, agents: 0 });
  const edited = { ...saved, items: [] };
  boardSession.update(edited);
  await syncExternalChanges();
  expect(boardSession.dirty()).toBe(true);
  expect(boardSession.get()?.revision).toBe(3);
  expect(invoke).not.toHaveBeenCalledWith('board_load');
});

it('does nothing when both revisions are current', async () => {
  const { syncExternalChanges, useAgentStatus } = await setup({ board: 3, agents: 5 });
  useAgentStatus.setState({ revision: 5 });
  await syncExternalChanges();
  expect(invoke.mock.calls.map((c) => c[0])).toEqual(['board_revisions']);
  expect(loadNotes).not.toHaveBeenCalled();
});
