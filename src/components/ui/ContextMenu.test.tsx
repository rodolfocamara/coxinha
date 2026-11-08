import { fireEvent, render, screen, waitFor, cleanup } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { useState } from 'react';
import { ContextMenuProvider, useContextActions } from './ContextMenu';
import { Sheet } from './Sheet';
import '../../lib/i18n';

afterEach(() => {
  cleanup();
  window.getSelection()?.removeAllRanges();
});
function Targets({ run, blocked = false }: { run: (id: string) => void; blocked?: boolean }) {
  const a = useContextActions(() => [{ id: 'a', label: 'Act on A', run: () => run('a') }]);
  const b = useContextActions(() => [
    { id: 'b', label: 'Act on B', disabled: blocked, run: () => run('b') },
  ]);
  return (
    <>
      <button {...a} onClick={() => run('primary')}>
        A
      </button>
      <button {...b}>
        B
        <svg data-testid="icon">
          <path />
        </svg>
      </button>
      <input aria-label="Title" />
      <input type="checkbox" aria-label="Flag" />
      <div data-testid="empty">Empty</div>
    </>
  );
}
const open = (target: HTMLElement) =>
  fireEvent.contextMenu(target, { button: 2, clientX: 40, clientY: 40 });

describe('context menu contract', () => {
  it('opens the object under the pointer without primary click and executes that object', async () => {
    const run = vi.fn();
    render(
      <ContextMenuProvider>
        <Targets run={run} />
      </ContextMenuProvider>
    );
    open(screen.getByText('A'));
    expect(await screen.findByRole('menuitem', { name: 'Act on A' })).toBeVisible();
    expect(run).not.toHaveBeenCalled();
    fireEvent.keyDown(screen.getByRole('menu'), { key: 'Escape' });
    await waitFor(() => expect(screen.queryByRole('menu')).not.toBeInTheDocument());
    open(screen.getByTestId('icon') as unknown as HTMLElement);
    fireEvent.click(await screen.findByRole('menuitem', { name: 'Act on B' }));
    await waitFor(() => expect(run).toHaveBeenCalledExactlyOnceWith('b'));
  });

  it('preserves editing and selected text, suppresses only the generic background menu', () => {
    render(
      <ContextMenuProvider>
        <Targets run={vi.fn()} />
      </ContextMenuProvider>
    );
    expect(open(screen.getByRole('textbox'))).toBe(true);
    expect(open(screen.getByTestId('empty'))).toBe(false);
    expect(open(screen.getByRole('checkbox', { name: 'Flag' }))).toBe(false);
    const range = document.createRange();
    range.selectNodeContents(screen.getByText('A'));
    window.getSelection()?.addRange(range);
    expect(open(screen.getByText('A'))).toBe(true);
    expect(screen.queryByRole('menu')).not.toBeInTheDocument();
  });

  it('revalidates a command that became unavailable after the menu opened', async () => {
    const run = vi.fn();
    const view = render(
      <ContextMenuProvider>
        <Targets run={run} />
      </ContextMenuProvider>
    );
    open(screen.getByText('B'));
    const command = await screen.findByRole('menuitem', { name: 'Act on B' });
    view.rerender(
      <ContextMenuProvider>
        <Targets run={run} blocked />
      </ContextMenuProvider>
    );
    fireEvent.click(command);
    await Promise.resolve();
    expect(run).not.toHaveBeenCalled();
  });

  it('positions an invocation without mouse coordinates and closes on Escape', async () => {
    render(
      <ContextMenuProvider>
        <Targets run={vi.fn()} />
      </ContextMenuProvider>
    );
    const button = screen.getByText('A');
    button.focus();
    fireEvent.contextMenu(button, { clientX: 0, clientY: 0 });
    expect(await screen.findByRole('menuitem', { name: 'Act on A' })).toBeVisible();
    fireEvent.keyDown(screen.getByRole('menu'), { key: 'Escape' });
    await waitFor(() => expect(screen.queryByRole('menu')).not.toBeInTheDocument());
    expect(button).toHaveFocus();
  });

  it('portals inside a modal sheet and closes only the menu', async () => {
    function Fixture() {
      const [shown, show] = useState(true);
      return (
        <Sheet open={shown} onOpenChange={show} title="Sheet" closeLabel="Close">
          <Targets run={vi.fn()} />
        </Sheet>
      );
    }
    render(
      <ContextMenuProvider>
        <Fixture />
      </ContextMenuProvider>
    );
    open(screen.getByText('B'));
    const menu = await screen.findByRole('menu');
    expect(screen.getByRole('dialog')).toContainElement(menu);
    fireEvent.keyDown(menu, { key: 'Escape' });
    await waitFor(() => expect(screen.queryByRole('menu')).not.toBeInTheDocument());
    expect(screen.getByRole('dialog')).toBeVisible();
  });
});

it('executes a menu command inside a sheet without dismissing its parent dialog', async () => {
  const run = vi.fn();
  render(
    <ContextMenuProvider>
      <Sheet open onOpenChange={vi.fn()} title="Parent" closeLabel="Close">
        <Targets run={run} />
      </Sheet>
    </ContextMenuProvider>
  );
  open(screen.getByText('B'));
  fireEvent.click(await screen.findByRole('menuitem', { name: 'Act on B' }));
  await waitFor(() => expect(run).toHaveBeenCalledExactlyOnceWith('b'));
  expect(screen.getByRole('dialog')).toBeVisible();
});
