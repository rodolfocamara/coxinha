import { render, screen, fireEvent, cleanup, waitFor } from '@testing-library/react';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { DeleteMeetings } from './DeleteMeetings';
import i18n from '../../lib/i18n';
import type { Session } from '../sessions/sessions';

const invoke = vi.hoisted(() => vi.fn());
vi.mock('@tauri-apps/api/core', async (original) => ({
  ...(await original<typeof import('@tauri-apps/api/core')>()),
  invoke,
}));
vi.mock('@tanstack/react-router', async (original) => ({
  ...(await original<typeof import('@tanstack/react-router')>()),
  useNavigate: () => vi.fn(),
}));
beforeEach(async () => {
  await i18n.changeLanguage('en');
  invoke.mockClear();
});
afterEach(cleanup);
it('requires confirmation, preserves an unselected meeting and blocks the live session', async () => {
  const session = (id: string, live = false) =>
    ({
      id,
      title: id,
      created_at: '2026-11-27T10:00:00Z',
      live: live ? { paused: false } : null,
    }) as Session;
  render(
    <QueryClientProvider client={new QueryClient()}>
      <DeleteMeetings
        sessions={[session('first'), session('second'), session('third'), session('live', true)]}
      />
    </QueryClientProvider>
  );
  fireEvent.click(screen.getByRole('button', { name: 'Delete local meetings' }));
  fireEvent.click(screen.getByRole('checkbox', { name: /first/ }));
  fireEvent.click(screen.getByRole('checkbox', { name: /second/ }));
  expect(screen.getByRole('checkbox', { name: /live/ })).toBeDisabled();
  expect(invoke).not.toHaveBeenCalled();
  fireEvent.click(screen.getByRole('button', { name: 'Delete (2)' }));
  await waitFor(() =>
    expect(invoke).toHaveBeenCalledWith('library_delete_local_sessions', {
      ids: ['first', 'second'],
    })
  );
});
