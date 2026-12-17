import { cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import '../../lib/i18n';
import type { Session } from '../sessions/sessions';
import { WelcomePanel } from './WelcomePanel';

const mocks = vi.hoisted(() => ({
  status: vi.fn(),
  markOffered: vi.fn(),
  openWeek: vi.fn(),
  connect: vi.fn(),
  toggleCapture: vi.fn(),
  outlook: { connected: false, busy: false, connecting: false, error: '' },
}));

vi.mock('../weekContext/weekContext', () => ({
  weekContext: { status: mocks.status, markOffered: mocks.markOffered },
  openWeekContext: mocks.openWeek,
}));
vi.mock('../agenda/useOutlookConnection', () => ({
  useOutlookConnection: () => ({ ...mocks.outlook, connect: mocks.connect }),
}));
vi.mock('../capture/captureActions', () => ({ toggleCapture: mocks.toggleCapture }));

const meeting = { meeting_id: 'm1', title: 'Kickoff' } as unknown as Session;

beforeEach(() => {
  vi.clearAllMocks();
  localStorage.clear();
  mocks.outlook = { connected: false, busy: false, connecting: false, error: '' };
  mocks.status.mockResolvedValue({ offered: false, modelTarget: null });
  mocks.markOffered.mockResolvedValue(undefined);
  mocks.toggleCapture.mockResolvedValue(null);
});
afterEach(cleanup);

const panel = () =>
  screen.findByRole('region', { name: /Welcome to Coxinha|Bem-vindo ao Coxinha/ });

it('shows three pending steps on an empty profile', async () => {
  render(<WelcomePanel sessions={[]} onOutlookConnected={vi.fn()} />);
  const region = await panel();
  expect(within(region).getAllByRole('listitem')).toHaveLength(3);
  expect(within(region).queryByText(/\((done|feito)\)/)).toBeNull();
  expect(within(region).getByRole('img')).toHaveAttribute('alt');
});

it('runs each step in one click', async () => {
  render(<WelcomePanel sessions={[]} onOutlookConnected={vi.fn()} />);
  const region = await panel();
  fireEvent.click(within(region).getByRole('button', { name: /Tell my week|Contar a semana/ }));
  expect(mocks.openWeek).toHaveBeenCalledOnce();
  expect(mocks.markOffered).toHaveBeenCalledOnce();
  fireEvent.click(within(region).getByRole('button', { name: /^(Connect|Conectar)$/ }));
  expect(mocks.connect).toHaveBeenCalledOnce();
  fireEvent.click(within(region).getByRole('button', { name: /Record now|Gravar agora/ }));
  expect(mocks.toggleCapture).toHaveBeenCalledOnce();
  expect(
    within(region).getByText(/Tell what happened|Conte o que rolou/).parentElement
  ).toHaveTextContent(/done|feito/);
});

it('marks finished steps and leaves when all three are done', async () => {
  mocks.outlook.connected = true;
  render(<WelcomePanel sessions={[]} onOutlookConnected={vi.fn()} />);
  const region = await panel();
  expect(within(region).queryByRole('button', { name: /^(Connect|Conectar)$/ })).toBeNull();
  expect(within(region).getByText(/Connect Outlook|Conecte o Outlook/)).toHaveTextContent(
    /done|feito/
  );
  mocks.status.mockResolvedValue({ offered: true, modelTarget: null });
  cleanup();
  render(<WelcomePanel sessions={[meeting]} onOutlookConnected={vi.fn()} />);
  await waitFor(() => expect(mocks.status).toHaveBeenCalledTimes(2));
  await waitFor(() =>
    expect(screen.queryByRole('region', { name: /Welcome|Bem-vindo/ })).toBeNull()
  );
});

it('stays hidden after Hide, across restarts', async () => {
  render(<WelcomePanel sessions={[]} onOutlookConnected={vi.fn()} />);
  const region = await panel();
  fireEvent.click(within(region).getByRole('button', { name: /Hide this welcome|Esconder/ }));
  expect(screen.queryByRole('region', { name: /Welcome|Bem-vindo/ })).toBeNull();
  cleanup();
  render(<WelcomePanel sessions={[]} onOutlookConnected={vi.fn()} />);
  await waitFor(() => expect(mocks.status).toHaveBeenCalledTimes(2));
  expect(screen.queryByRole('region', { name: /Welcome|Bem-vindo/ })).toBeNull();
});

it('waits for the meeting list before deciding', async () => {
  render(<WelcomePanel sessions={null} onOutlookConnected={vi.fn()} />);
  await waitFor(() => expect(mocks.status).toHaveBeenCalledOnce());
  expect(screen.queryByRole('region', { name: /Welcome|Bem-vindo/ })).toBeNull();
});

it('pauses the demo on a still picture and offers reduced motion one', async () => {
  render(<WelcomePanel sessions={[]} onOutlookConnected={vi.fn()} />);
  const region = await panel();
  const img = within(region).getByRole('img');
  expect(img.getAttribute('src')).toMatch(/\.webp/);
  expect(region.querySelector('source[media="(prefers-reduced-motion: reduce)"]')).not.toBeNull();
  fireEvent.click(within(region).getByRole('button', { name: /Pause demo|Pausar/ }));
  expect(within(region).getByRole('img').getAttribute('src')).toMatch(/\.png/);
  expect(
    within(region).getByRole('button', { name: /Play demo|Ver demonstração/ })
  ).toHaveAttribute('aria-pressed', 'true');
});
