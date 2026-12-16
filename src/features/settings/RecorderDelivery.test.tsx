import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, expect, it, vi } from 'vitest';
import '../../lib/i18n';
import { invoke } from '@tauri-apps/api/core';
import { RecorderDelivery } from './RecorderDelivery';

vi.mock('@tauri-apps/api/core', () => ({ isTauri: () => true, invoke: vi.fn() }));
afterEach(() => {
  cleanup();
  vi.resetAllMocks();
});

it('does not connect on mount or when expanding setup', async () => {
  vi.mocked(invoke).mockResolvedValue({ connected: false });
  render(<RecorderDelivery />);
  fireEvent.click(screen.getByRole('button', { name: 'Set up OneDrive' }));
  expect(screen.getByRole('button', { name: 'Connect OneDrive' })).toBeDisabled();
  expect(invoke).toHaveBeenCalledTimes(1);
  expect(invoke).toHaveBeenCalledWith('recorder_delivery', { action: 'status', value: '' });
  fireEvent.change(screen.getByRole('textbox'), { target: { value: 'test' } });
  vi.mocked(invoke).mockResolvedValueOnce({ code: 'SYNTHETIC' });
  fireEvent.click(screen.getByRole('button', { name: 'Connect OneDrive' }));
  expect(await screen.findByText('SYNTHETIC')).toBeVisible();
  fireEvent.click(screen.getByRole('button', { name: 'Cancel' }));
  await waitFor(() => expect(screen.queryByText('SYNTHETIC')).toBeNull());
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
