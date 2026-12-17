import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { beforeEach, expect, it, vi } from 'vitest';
import { invoke } from '@tauri-apps/api/core';
import i18n from '../../lib/i18n';
import { AudioRetentionRows } from './AudioRetentionRows';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn(), isTauri: () => true }));
const mocked = vi.mocked(invoke);

beforeEach(async () => {
  await i18n.changeLanguage('en');
  mocked.mockReset();
});

it('loads the policy, saves a new period and turns removal off', async () => {
  mocked.mockImplementation(async (command, args) => {
    if (command === 'audio_retention_settings') return { enabled: true, days: 7 };
    const { settings } = args as { settings: { enabled: boolean; days: number } };
    return { ...settings, days: Math.min(365, Math.max(7, settings.days)) };
  });
  render(<AudioRetentionRows />);
  const days = await screen.findByRole('spinbutton', { name: 'Days to keep audio' });
  await waitFor(() => expect(days).toHaveValue(7));
  fireEvent.change(days, { target: { value: '2' } });
  fireEvent.blur(days);
  await waitFor(() =>
    expect(mocked).toHaveBeenCalledWith('set_audio_retention_settings', {
      settings: { enabled: true, days: 2 },
    })
  );
  await waitFor(() => expect(days).toHaveValue(7));
  fireEvent.click(screen.getByRole('checkbox', { name: 'Remove meeting audio automatically' }));
  await waitFor(() => expect(days).toBeDisabled());
  expect(mocked).toHaveBeenLastCalledWith('set_audio_retention_settings', {
    settings: { enabled: false, days: 7 },
  });
});

it('keeps both rows on screen, disabled, when the policy cannot be read', async () => {
  mocked.mockRejectedValue('library unavailable');
  render(<AudioRetentionRows />);
  expect(
    await screen.findByText('Audio retention is unavailable: library unavailable')
  ).toBeVisible();
  expect(screen.getByRole('checkbox')).toBeDisabled();
  expect(screen.getByRole('spinbutton')).toBeDisabled();
});
