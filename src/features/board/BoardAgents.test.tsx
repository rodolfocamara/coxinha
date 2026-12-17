import { act, fireEvent, render, screen } from '@testing-library/react';
import { beforeEach, expect, it, vi } from 'vitest';
import type { ReactNode } from 'react';
import type { Note } from '../../lib/bindings';
import type { Board, BoardItem } from './model';

const invoke = vi.hoisted(() => vi.fn());
const fitView = vi.hoisted(() => vi.fn());
vi.mock('@tauri-apps/api/core', () => ({ invoke }));
vi.mock('@xyflow/react', () => ({
  Panel: ({ children }: { children: ReactNode }) => <div>{children}</div>,
  useReactFlow: () => ({ fitView }),
}));
vi.mock('react-i18next', () => ({
  useTranslation: () => ({
    t: (key: string, o?: Record<string, unknown>) =>
      o && 'count' in o ? `${key}:${o.count}` : key,
  }),
}));

import { AgentChip, WaitingPanel } from './BoardAgents';
import { useAgentStatus } from './agentStatus';

const entry = (status: string, extra = {}) => ({
  status,
  updatedAt: '2026-12-05T10:00:00Z',
  ...extra,
});
const card = (id: string, noteId: string): BoardItem => ({
  id,
  kind: 'card',
  x: 0,
  y: 0,
  width: 220,
  height: 104,
  color: 'neutral',
  label: '',
  noteId,
  notePath: `notes/${noteId}.md`,
});
const note = (id: string) => ({ id, path: `notes/${id}.md`, title: id }) as Note;

beforeEach(() => {
  invoke.mockReset();
  fitView.mockReset();
  useAgentStatus.setState({ entries: {}, revision: null });
});

it('shows the assistant status, agent and links, and opens them through the backend', () => {
  useAgentStatus.setState({
    entries: {
      n1: entry('working', {
        agent: 'Claude',
        thread: 't3-thread://v2/env/abc',
        threadTitle: 'Fix calendar',
        pr: 'https://github.com/o/r/pull/47',
      }),
    },
    revision: 1,
  });
  render(<AgentChip noteId="n1" />);
  expect(screen.getByText('workspace.agent.status.working')).toBeInTheDocument();
  expect(screen.getByText('Claude')).toBeInTheDocument();
  invoke.mockResolvedValue(null);
  fireEvent.click(screen.getByText('Fix calendar'));
  fireEvent.click(screen.getByRole('button', { name: 'workspace.agent.openPr' }));
  expect(invoke).toHaveBeenCalledWith('board_agents_open', { noteId: 'n1', target: 'thread' });
  expect(invoke).toHaveBeenCalledWith('board_agents_open', { noteId: 'n1', target: 'pr' });
});

it('renders nothing for a card without status', () => {
  const { container } = render(<AgentChip noteId="n1" />);
  expect(container).toBeEmptyDOMElement();
});

it('clearing from the card removes the entry', async () => {
  useAgentStatus.setState({ entries: { n1: entry('waiting') }, revision: 1 });
  invoke.mockResolvedValueOnce({ version: 1, revision: 2, entries: {} });
  render(<AgentChip noteId="n1" />);
  await act(async () => {
    fireEvent.click(screen.getByRole('button', { name: 'workspace.agent.clear' }));
  });
  expect(invoke).toHaveBeenCalledWith('board_agents_clear', { noteId: 'n1' });
  expect(screen.queryByText('workspace.agent.status.waiting')).not.toBeInTheDocument();
});

it('counts the cards waiting on the owner and fits the view to them', () => {
  const board = { items: [card('c1', 'n1'), card('c2', 'n2'), card('c3', 'n3')] } as Board;
  const notes = ['n1', 'n2', 'n3'].map(note);
  useAgentStatus.setState({
    entries: { n1: entry('waiting'), n2: entry('working'), n3: entry('waiting') },
    revision: 1,
  });
  render(<WaitingPanel board={board} notes={notes} />);
  fireEvent.click(screen.getByRole('button', { name: 'workspace.agent.waiting:2' }));
  expect(fitView).toHaveBeenCalledWith(
    expect.objectContaining({ nodes: [{ id: 'c1' }, { id: 'c3' }] })
  );
});

it('hides the count when nothing waits', () => {
  useAgentStatus.setState({ entries: { n1: entry('done') }, revision: 1 });
  const { container } = render(
    <WaitingPanel board={{ items: [card('c1', 'n1')] } as Board} notes={[note('n1')]} />
  );
  expect(container).toBeEmptyDOMElement();
});
