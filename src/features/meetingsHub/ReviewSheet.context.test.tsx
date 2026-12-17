import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { useState } from 'react';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { ContextMenuProvider } from '../../components/ui/ContextMenu';
import i18n from '../../lib/i18n';
import { ReviewSheet } from './ReviewSheet';
import type { MeetingRow } from './meetingRows';

const navigate = vi.hoisted(() => vi.fn());
vi.mock('@tanstack/react-router', () => ({ useNavigate: () => navigate }));
vi.mock('../meetings/library', async (original) => ({
  ...(await original<typeof import('../meetings/library')>()),
  library: { available: () => false },
}));
const row: MeetingRow = {
  kind: 'session',
  key: 's:reviewed',
  title: 'Review item',
  event: null,
  start: new Date('2026-11-01T09:00:00Z'),
  end: new Date('2026-11-01T10:00:00Z'),
  session: {
    id: 'reviewed',
    title: 'Review item',
    starts_at: '2026-11-01T09:00:00Z',
    ends_at: '2026-11-01T10:00:00Z',
    status: 'completed',
    origin: 'manual',
    meeting_id: 'recording',
    personal_note: null,
    created_at: '2026-11-01T09:00:00Z',
    note_error: null,
    recording: null,
  },
};
function Fixture() {
  const [open, setOpen] = useState(true);
  return (
    <QueryClientProvider client={new QueryClient()}>
      <ContextMenuProvider>
        <ReviewSheet
          open={open}
          onOpenChange={setOpen}
          rows={[row]}
          now={new Date('2026-11-08T12:00:00Z')}
          isLive={() => false}
          attention={() => 'failed'}
          onOpen={vi.fn()}
        />
      </ContextMenuProvider>
    </QueryClientProvider>
  );
}
beforeEach(async () => {
  navigate.mockClear();
  await i18n.changeLanguage('en');
});
afterEach(cleanup);
it.each([
  ['Open', undefined],
  ['Open notes', 'notes'],
] as const)('closes the review sheet before %s navigates', async (label, panel) => {
  render(<Fixture />);
  fireEvent.contextMenu(screen.getByRole('button', { name: /Review item/ }), {
    button: 2,
    clientX: 100,
    clientY: 100,
  });
  fireEvent.click(await screen.findByRole('menuitem', { name: label }));
  await waitFor(() =>
    expect(navigate).toHaveBeenCalledWith({
      to: '/meetings/$sessionId',
      params: { sessionId: 'reviewed' },
      search: { panel },
    })
  );
  await waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument());
});

it('keeps a navigation failure visible after the review sheet has closed', async () => {
  navigate.mockRejectedValueOnce(new Error('Navigation failed'));
  render(<Fixture />);
  fireEvent.contextMenu(screen.getByRole('button', { name: /Review item/ }), {
    button: 2,
    clientX: 100,
    clientY: 100,
  });
  fireEvent.click(await screen.findByRole('menuitem', { name: 'Open' }));
  await waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument());
  expect(await screen.findByRole('alert')).toHaveTextContent('Could not complete this action');
});
