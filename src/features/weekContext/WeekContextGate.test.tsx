import { render, waitFor } from '@testing-library/react';
import { beforeEach, expect, it, vi } from 'vitest';
import { invoke } from '@tauri-apps/api/core';
import { resetWeekContextGateForTests, WeekContextGate } from './WeekContextGate';
import { profileIsEmpty } from './weekContext';

const navigate = vi.fn();
vi.mock('@tanstack/react-router', () => ({ useNavigate: () => navigate }));
vi.mock('@tauri-apps/api/core', async (original) => ({
  ...(await original<object>()),
  invoke: vi.fn(),
}));
vi.mock('../sessions/sessions', () => ({ sessions: { list: () => invoke('library_sessions') } }));

type Profile = {
  offered: boolean;
  notes: number;
  sessions: number;
  recordings: number;
  people: number;
};
let profile: Profile;
const many = (n: number) => Array.from({ length: n }, (_, i) => ({ id: String(i) }));

beforeEach(() => {
  vi.mocked(invoke).mockReset();
  navigate.mockReset();
  resetWeekContextGateForTests();
  profile = { offered: false, notes: 0, sessions: 0, recordings: 0, people: 0 };
  vi.mocked(invoke).mockImplementation(async (command: string) => {
    switch (command) {
      case 'week_context_status':
        return { offered: profile.offered, modelTarget: null };
      case 'week_context_mark_offered':
        profile.offered = true;
        return null;
      case 'list_notes':
        return many(profile.notes);
      case 'library_sessions':
        return many(profile.sessions);
      case 'library_list':
        return many(profile.recordings);
      case 'library_voice_profiles':
        return { profileGeneration: 1, profiles: many(profile.people) };
      default:
        throw new Error(`unexpected ${command}`);
    }
  });
});

const calls = (command: string) => vi.mocked(invoke).mock.calls.filter(([c]) => c === command);

it('opens the step once on an empty profile and records the offer first', async () => {
  render(<WeekContextGate />);
  await waitFor(() => expect(navigate).toHaveBeenCalledWith({ to: '/week' }));
  expect(calls('week_context_mark_offered')).toHaveLength(1);
  const order = vi.mocked(invoke).mock.invocationCallOrder;
  const marked = vi.mocked(invoke).mock.calls.findIndex(([c]) => c === 'week_context_mark_offered');
  expect(order[marked]).toBeLessThan(navigate.mock.invocationCallOrder[0]);

  // The next start sees the flag and stays where it is.
  navigate.mockReset();
  resetWeekContextGateForTests();
  render(<WeekContextGate />);
  await waitFor(() => expect(calls('week_context_status')).toHaveLength(2));
  await new Promise((r) => setTimeout(r, 20));
  expect(navigate).not.toHaveBeenCalled();
});

it.each([
  ['notes', { notes: 1 }],
  ['meetings', { sessions: 2 }],
  ['recordings', { recordings: 1 }],
  ['people', { people: 3 }],
])('never opens by itself when the profile has %s', async (_, content) => {
  Object.assign(profile, content);
  render(<WeekContextGate />);
  await waitFor(() => expect(calls('library_voice_profiles')).toHaveLength(1));
  await new Promise((r) => setTimeout(r, 20));
  expect(navigate).not.toHaveBeenCalled();
  expect(calls('week_context_mark_offered')).toHaveLength(0);
});

it('checks once per app run, even when remounted', async () => {
  profile.offered = true;
  const first = render(<WeekContextGate />);
  first.unmount();
  render(<WeekContextGate />);
  await waitFor(() => expect(calls('week_context_status')).toHaveLength(1));
  expect(navigate).not.toHaveBeenCalled();
});

it('an empty profile is one without notes, meetings, recordings or people', async () => {
  expect(await profileIsEmpty()).toBe(true);
  profile.people = 1;
  expect(await profileIsEmpty()).toBe(false);
});
