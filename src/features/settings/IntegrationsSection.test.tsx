import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import '../../lib/i18n';
import { calendar, emptyCalendar } from '../agenda/calendar';
import { IntegrationsSection } from './IntegrationsSection';

vi.mock('../agenda/calendar', () => ({
  emptyCalendar: { account: null, syncedAt: null, events: [] },
  onCalendarChanged: () => () => {},
  calendar: {
    status: vi.fn(),
    begin: vi.fn(),
    complete: vi.fn(),
    cancel: vi.fn(),
    sync: vi.fn(),
    disconnect: vi.fn(),
  },
}));
vi.mock('@tauri-apps/plugin-shell', () => ({ open: vi.fn() }));
beforeEach(() => {
  vi.clearAllMocks();
  localStorage.clear();
  vi.stubEnv('VITE_OUTLOOK_CLIENT_ID', '');
  vi.stubEnv('VITE_OUTLOOK_TENANT', '');
});
afterEach(() => {
  cleanup();
  vi.unstubAllEnvs();
});

it('offers Connect for a disconnected Outlook account without starting authorization', async () => {
  vi.mocked(calendar.status).mockResolvedValue(emptyCalendar);
  localStorage.setItem('outlook.clientId', '00000000-0000-4000-8000-0000000000c1');
  render(<IntegrationsSection onOpenAgenda={vi.fn()} />);
  await waitFor(() => expect(calendar.status).toHaveBeenCalledOnce());
  const card = screen.getByRole('region', { name: /Outlook calendar|Agenda do Outlook/ });
  expect(card).toHaveTextContent(/Not connected|Não conectado/);
  expect(screen.getByRole('button', { name: /Connect Outlook|Conectar Outlook/ })).toBeEnabled();
  expect(screen.queryByRole('button', { name: /Sync now|Sincronizar agora/ })).toBeNull();
  expect(screen.queryByRole('button', { name: /Open agenda|Abrir agenda/ })).toBeNull();
  expect(calendar.begin).not.toHaveBeenCalled();
});

it('offers Sync, Disconnect and Open agenda once connected', async () => {
  vi.mocked(calendar.status).mockResolvedValue({
    account: 'subject-a',
    syncedAt: '2026-10-29T12:00:00Z',
    events: [],
  });
  vi.mocked(calendar.sync).mockResolvedValue({
    account: 'subject-a',
    syncedAt: '2026-10-29T13:00:00Z',
    events: [],
  });
  const openAgenda = vi.fn();
  render(<IntegrationsSection onOpenAgenda={openAgenda} />);
  expect(await screen.findByText(/^(Connected|Conectado)$/)).toBeVisible();
  expect(screen.queryByRole('button', { name: /Connect Outlook|Conectar Outlook/ })).toBeNull();
  fireEvent.click(screen.getByRole('button', { name: /Open agenda|Abrir agenda/ }));
  expect(openAgenda).toHaveBeenCalledOnce();
  fireEvent.click(screen.getByRole('button', { name: /Sync now|Sincronizar agora/ }));
  await waitFor(() => expect(calendar.sync).toHaveBeenCalledOnce());
  expect(
    screen.getByRole('button', { name: /Disconnect and remove cache|Desconectar e remover cache/ })
  ).toBeEnabled();
});

const BUILT_IN = {
  clientId: 'ba200fe3-4202-4c1a-92a7-271f934f2521',
  tenant: 'organizations',
};

const SAVED_TENANT = '00000000-0000-4000-8000-0000000000d1';

function signIn() {
  vi.mocked(calendar.begin).mockResolvedValue({ id: 'attempt', url: 'https://login.example' });
  vi.mocked(calendar.complete).mockResolvedValue(emptyCalendar);
  fireEvent.click(screen.getByRole('button', { name: /Connect Outlook|Conectar Outlook/ }));
}

it('connects with the built-in app registration when the build sets no client ID', async () => {
  vi.mocked(calendar.status).mockResolvedValue(emptyCalendar);
  render(<IntegrationsSection />);
  await waitFor(() => expect(calendar.status).toHaveBeenCalledOnce());
  expect(screen.queryByRole('textbox')).toBeNull();
  expect(screen.queryByText(/Application \(client\) ID/)).toBeNull();
  signIn();
  await waitFor(() =>
    expect(calendar.begin).toHaveBeenCalledWith(BUILT_IN.clientId, BUILT_IN.tenant)
  );
  await waitFor(() => expect(calendar.complete).toHaveBeenCalledOnce());
  expect(localStorage.getItem('outlook.clientId')).toBeNull();
  expect(localStorage.getItem('outlook.tenant')).toBeNull();
});

it('keeps a client ID and tenant saved by an earlier version', async () => {
  vi.mocked(calendar.status).mockResolvedValue(emptyCalendar);
  const saved = '00000000-0000-4000-8000-0000000000c1';
  localStorage.setItem('outlook.clientId', saved);
  localStorage.setItem('outlook.tenant', SAVED_TENANT);
  render(<IntegrationsSection />);
  await waitFor(() => expect(calendar.status).toHaveBeenCalledOnce());
  signIn();
  await waitFor(() => expect(calendar.begin).toHaveBeenCalledWith(saved, SAVED_TENANT));
  expect(localStorage.getItem('outlook.clientId')).toBe(saved);
  expect(localStorage.getItem('outlook.tenant')).toBe(SAVED_TENANT);
});

it('shows the client ID and tenant only after opening the advanced section', async () => {
  vi.mocked(calendar.status).mockResolvedValue(emptyCalendar);
  render(<IntegrationsSection />);
  await waitFor(() => expect(calendar.status).toHaveBeenCalledOnce());
  const summary = screen.getByText(
    /Use another Microsoft app registration|Usar outro registro de aplicativo da Microsoft/
  );
  const details = summary.closest('details')!;
  details.open = true;
  fireEvent(details, new Event('toggle'));
  const clientId = await screen.findByRole('textbox', { name: /Application \(client\) ID/ });
  expect(clientId).toHaveValue('');
  const custom = '00000000-0000-4000-8000-0000000000c2';
  fireEvent.change(clientId, { target: { value: custom } });
  signIn();
  await waitFor(() => expect(calendar.begin).toHaveBeenCalledWith(custom, BUILT_IN.tenant));
  expect(localStorage.getItem('outlook.clientId')).toBe(custom);
  expect(localStorage.getItem('outlook.tenant')).toBeNull();
});

it('explains a sign-in cancelled in the browser in plain words', async () => {
  vi.mocked(calendar.status).mockResolvedValue(emptyCalendar);
  render(<IntegrationsSection />);
  await waitFor(() => expect(calendar.status).toHaveBeenCalledOnce());
  vi.mocked(calendar.begin).mockResolvedValue({ id: 'attempt', url: 'https://login.example' });
  vi.mocked(calendar.complete).mockRejectedValue(new Error('calendar.cancelled'));
  vi.mocked(calendar.cancel).mockResolvedValue(undefined);
  fireEvent.click(screen.getByRole('button', { name: /Connect Outlook|Conectar Outlook/ }));
  expect(await screen.findByText(/Sign-in was cancelled|O login foi cancelado/)).toBeVisible();
});
