import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { beforeEach, expect, it, vi } from 'vitest';
import i18n from '../../lib/i18n';
import { AudioRetention } from './AudioRetention';
import { library, type AudioRetention as Retention } from './library';

const base: Retention = {
  enabled: true,
  days: 7,
  keep: false,
  processedSeenAt: Date.UTC(2026, 11, 1, 12) / 1000,
  removeAfter: null,
  removedAt: null,
  removedBytes: null,
};

beforeEach(async () => {
  await i18n.changeLanguage('en');
  vi.restoreAllMocks();
});

it('shows the removal date and keeps the audio on request', async () => {
  const keep = vi.spyOn(library, 'keepAudio').mockResolvedValue(null);
  render(<AudioRetention meetingId="m1" retention={base} />);
  expect(screen.getByText(/Audio is kept until Dec 8, 2026/)).toBeVisible();
  const box = screen.getByRole('checkbox', { name: 'Keep audio' });
  fireEvent.click(box);
  await waitFor(() => expect(keep).toHaveBeenCalledWith('m1', true));
  expect(await screen.findByText('Audio kept until you turn this off.')).toBeVisible();
  expect(box).toBeChecked();
});

it('says when the clock has not started, when removal is off and when audio is gone', () => {
  const { rerender } = render(
    <AudioRetention meetingId="m1" retention={{ ...base, processedSeenAt: null }} />
  );
  expect(screen.getByText('Audio is removed 7 days after processing.')).toBeVisible();
  rerender(<AudioRetention meetingId="m2" retention={{ ...base, enabled: false }} />);
  expect(screen.getByText('Audio is kept: automatic removal is off.')).toBeVisible();
  rerender(
    <AudioRetention meetingId="m3" retention={{ ...base, removedAt: base.processedSeenAt }} />
  );
  expect(screen.getByText(/Audio removed on Dec 1, 2026/)).toBeVisible();
  expect(screen.queryByRole('checkbox')).toBeNull();
});

it('reports a failed change and leaves the switch as it was', async () => {
  vi.spyOn(library, 'keepAudio').mockRejectedValue('library busy');
  render(<AudioRetention meetingId="m1" retention={base} />);
  fireEvent.click(screen.getByRole('checkbox', { name: 'Keep audio' }));
  expect(await screen.findByRole('alert')).toHaveTextContent('Could not change: library busy');
  expect(screen.getByRole('checkbox')).not.toBeChecked();
});
