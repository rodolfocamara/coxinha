import { expect, it } from 'vitest';
import { removeItem } from '../board/model';
import { fixtureBoard } from './testing';
import { restore } from './useRemoveShortcut';

it('restores a removed area with its children and edges, keeping later moves', () => {
  const before = fixtureBoard();
  const removed = removeItem(before, 'a-crm');
  const moved = {
    ...removed,
    items: removed.items.map((i) => (i.id === 'c-comm' ? { ...i, x: 900 } : i)),
  };
  const back = restore(moved, before);
  expect(back.items.find((i) => i.id === 'a-crm')).toEqual(before.items[0]);
  expect(back.items.filter((i) => i.parentId === 'a-crm').map((i) => i.id)).toEqual([
    'c-integ',
    'c-api',
  ]);
  expect(back.items.find((i) => i.id === 'c-comm')!.x).toBe(900);

  const card = restore(removeItem(before, 'c-api'), before);
  expect(card.edges.map((e) => e.id).sort()).toEqual(['e-1', 'e-2']);
  expect(card.items).toHaveLength(before.items.length);
});

it('detaches the requested card rather than the selected card and restores its edges without deleting a note', async () => {
  const { renderHook, act, cleanup } = await import('@testing-library/react');
  const { vi } = await import('vitest');
  const { useRemoveShortcut } = await import('./useRemoveShortcut');
  const { boardSession, resetBoardSessionForTests } = await import('../board/persistence');
  const { useAppStore } = await import('../../lib/store');
  const before = fixtureBoard();
  boardSession.update(before);
  const deleteNote = vi.spyOn(useAppStore.getState(), 'deleteNote');
  const { result } = renderHook(() =>
    useRemoveShortcut({
      selected: before.items.find((item) => item.id === 'c-comm')!,
      remove: vi.fn(),
      removeNote: vi.fn(),
      title: (item) => item.id,
      onError: vi.fn(),
      detach: (id) => boardSession.update(removeItem(boardSession.get()!, id)),
    })
  );
  await act(() => result.current.detachItem(before.items.find((item) => item.id === 'c-api')!));
  expect(boardSession.get()!.items.some((item) => item.id === 'c-api')).toBe(false);
  expect(boardSession.get()!.items.some((item) => item.id === 'c-comm')).toBe(true);
  expect(deleteNote).not.toHaveBeenCalled();
  await act(async () => {
    result.current.undo();
  });
  expect(
    boardSession
      .get()!
      .edges.map((edge) => edge.id)
      .sort()
  ).toEqual(before.edges.map((edge) => edge.id).sort());
  expect(boardSession.get()!.items).toHaveLength(before.items.length);
  cleanup();
  resetBoardSessionForTests();
  deleteNote.mockRestore();
});
