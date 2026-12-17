import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import '../../lib/i18n';
import { useSystemChords } from '../../lib/shortcuts';
import type { ShortcutStatus } from '../../lib/bindings';
import { ShortcutNotice } from './ShortcutNotice';

vi.mock('@tanstack/react-router', () => ({ useNavigate: () => vi.fn() }));

const status = (action: ShortcutStatus['action'], chord: string): ShortcutStatus => ({
  action,
  chord,
  registered: false,
  failure: 'taken',
  detail: null,
  conflict: null,
  lastFiredMs: null,
});
const report = (...statuses: ShortcutStatus[]) =>
  useSystemChords.setState({ report: { statuses, wayland: true }, loaded: true });
const notice = () => screen.queryByRole('alert');

beforeEach(() => localStorage.clear());
afterEach(() => {
  cleanup();
  useSystemChords.setState({ report: null, loaded: false });
});

it('remembers Dismiss across restarts for the same chords (spec 0139 P3)', () => {
  report(status('meetings', 'Ctrl+Alt+T'));
  render(<ShortcutNotice />);
  fireEvent.click(screen.getByRole('button', { name: /Dismiss|Dispensar/ }));
  expect(notice()).toBeNull();
  cleanup();
  render(<ShortcutNotice />);
  expect(notice()).toBeNull();
});

it('shows again when a different chord fails', () => {
  report(status('meetings', 'Ctrl+Alt+T'));
  render(<ShortcutNotice />);
  fireEvent.click(screen.getByRole('button', { name: /Dismiss|Dispensar/ }));
  cleanup();
  report(status('meetings', 'Ctrl+Alt+T'), status('agenda', 'Ctrl+Alt+G'));
  render(<ShortcutNotice />);
  expect(notice()).toHaveTextContent(/Ctrl\+Alt\+G/);
});
