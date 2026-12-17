import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, expect, it, vi } from 'vitest';
import '../../lib/i18n';
import { invoke } from '@tauri-apps/api/core';
import { RecorderDelivery } from './RecorderDelivery';

vi.mock('@tauri-apps/api/core', () => ({ isTauri: () => true, invoke: vi.fn() }));
const launch = vi.hoisted(() => vi.fn());
vi.mock('@tauri-apps/plugin-shell', () => ({ open: launch }));
afterEach(() => {
  vi.unstubAllEnvs();
  cleanup();
  vi.resetAllMocks();
});

it('does not connect on mount or when expanding setup', async () => {
  vi.mocked(invoke).mockResolvedValue({ connected: false });
  render(<RecorderDelivery />);
  fireEvent.click(screen.getByRole('button', { name: 'Choose storage' }));
  expect(screen.getByRole('button', { name: 'Connect OneDrive' })).toBeDisabled();
  expect(invoke).toHaveBeenCalledTimes(1);
  expect(invoke).toHaveBeenCalledWith('recorder_delivery', { action: 'status', value: '' });
  fireEvent.change(screen.getByRole('textbox'), { target: { value: 'test' } });
  vi.mocked(invoke).mockResolvedValueOnce({ id: 'SYNTHETIC', url: 'https://example.test/start' });
  fireEvent.click(screen.getByRole('button', { name: 'Connect OneDrive' }));
  expect(await screen.findByText(/Finish signing/)).toBeVisible();
  expect(launch).toHaveBeenCalledWith('https://example.test/start');
  fireEvent.click(screen.getByRole('button', { name: 'Cancel' }));
  await waitFor(() => expect(screen.queryByText(/Finish signing/)).toBeNull());
});

it('reveals the private code only on explicit request and clears it on disconnect', async () => {
  vi.mocked(invoke).mockResolvedValue({ connected: true });
  render(<RecorderDelivery />);
  const pair = await screen.findByRole('button', { name: 'Pair phone' });
  expect(screen.queryByRole('img')).toBeNull();
  vi.mocked(invoke).mockResolvedValueOnce({ qr: '', text: 'synthetic' });
  fireEvent.click(pair);
  expect(await screen.findByRole('img')).toBeVisible();
  vi.mocked(invoke).mockResolvedValueOnce({ connected: false });
  fireEvent.click(screen.getByRole('button', { name: 'Stop receiving' }));
  await waitFor(() => expect(screen.queryByText('synthetic')).toBeNull());
});

it('uses build registrations and clears custom values on provider change', async () => {
  vi.stubEnv('VITE_RECORDER_MICROSOFT_CLIENT_ID', 'synthetic');
  vi.stubEnv('VITE_RECORDER_GOOGLE_CLIENT_ID', 'drive');
  vi.mocked(invoke).mockResolvedValue({ connected: false });
  render(<RecorderDelivery />);
  fireEvent.click(screen.getByRole('button', { name: 'Choose storage' }));
  expect(screen.getByRole('button', { name: 'Connect OneDrive' })).toBeEnabled();
  fireEvent.click(screen.getByText('Use a different app registration'));
  fireEvent.change(screen.getByLabelText('Desktop client ID'), { target: { value: 'custom' } });
  fireEvent.click(screen.getByRole('button', { name: 'Google Drive' }));
  fireEvent.click(screen.getByRole('button', { name: 'Connect Google Drive' }));
  expect(invoke).toHaveBeenCalledWith('recorder_delivery', {
    action: 'begin',
    value: JSON.stringify({ provider: 'google', client: 'drive' }),
  });
});

it('requires an explicit WebDAV folder and app password', () => {
  vi.mocked(invoke).mockResolvedValue({ connected: false });
  render(<RecorderDelivery />);
  fireEvent.click(screen.getByRole('button', { name: 'Choose storage' }));
  fireEvent.click(screen.getByRole('button', { name: 'WebDAV' }));
  expect(screen.getByRole('button', { name: 'Connect WebDAV' })).toBeDisabled();
  expect(screen.getByLabelText('App password')).toHaveAttribute('type', 'password');
  expect(invoke).toHaveBeenCalledTimes(1);
});
