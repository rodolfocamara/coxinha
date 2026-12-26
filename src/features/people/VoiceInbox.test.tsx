import { cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import i18n from '../../lib/i18n';
import { PeopleDirectory } from '../meetings/PeopleDirectory';
import { library, type UnnamedVoice, type VoiceInboxData } from '../meetings/library';
import { voiceCuration } from '../meetings/voiceCuration';

vi.mock('@tanstack/react-router', () => ({ useNavigate: () => vi.fn() }));
vi.mock('../sessions/sessions', () => ({
  useSessions: () => ({ data: [{ id: 's1', meeting_id: 'm1', title: 'Renamed roadmap' }] }),
}));
vi.mock('../meetings/library', () => ({
  library: {
    available: () => true,
    list: vi.fn(),
    detail: vi.fn(),
    audioUrl: (url: string) => url,
    voiceInbox: vi.fn(),
    participantContext: vi.fn(),
    createPerson: vi.fn(),
    confirmSpeaker: vi.fn(),
    rejectSpeaker: vi.fn(),
  },
}));
vi.mock('../meetings/voiceCuration', async (original) => ({
  ...(await original<typeof import('../meetings/voiceCuration')>()),
  voiceCuration: { profilesPage: vi.fn(), samplesPage: vi.fn(), revoke: vi.fn() },
}));

const voice = (n: number, title: string, removeAfter: number | null = null): UnnamedVoice => ({
  meetingId: `m${n}`,
  title,
  createdAt: '2026-11-02 14:00:00',
  job: `j${n}`,
  track: 'output',
  speaker: 'speaker-0',
  speechMs: 120_000,
  startMs: 5_000,
  endMs: 15_000,
  removeAfter,
});
let db: VoiceInboxData;
const settle = (job: string) => {
  db = {
    ...db,
    groups: db.groups.map((g) => g.filter((v) => v.job !== job)).filter((g) => g.length),
  };
};

beforeEach(async () => {
  vi.clearAllMocks();
  await i18n.changeLanguage('en');
  db = {
    groups: [
      [voice(1, 'Roadmap', 1_800_000_000), voice(2, 'Weekly'), voice(3, 'Budget')],
      [voice(4, 'Interview')],
    ],
    skipped: 1,
    people: [{ id: 'ana', name: 'Ana Prado' }],
  };
  vi.mocked(library.list).mockResolvedValue([]);
  vi.mocked(library.voiceInbox).mockImplementation(async () => db);
  vi.mocked(library.participantContext).mockImplementation(async (id) =>
    id === 'm2' ? [{ name: 'Bruno Example', email: 'bruno@example.test' }] : []
  );
  vi.mocked(library.createPerson).mockImplementation(async (name) => {
    db = { ...db, people: [...db.people, { id: 'new', name }] };
    return 'new';
  });
  vi.mocked(library.confirmSpeaker).mockImplementation(async (job) => settle(job));
  vi.mocked(library.rejectSpeaker).mockImplementation(async (job) => settle(job));
  vi.mocked(voiceCuration.profilesPage).mockResolvedValue({
    profileGeneration: 1,
    profiles: [{ personId: 'ana', name: 'Ana Prado' }],
    nextCursor: null,
    scannedRows: 1,
  });
  vi.mocked(voiceCuration.samplesPage).mockResolvedValue({
    profileGeneration: 1,
    personId: 'ana',
    samples: [],
    nextCursor: null,
    scannedRows: 0,
  });
});
afterEach(cleanup);

async function open() {
  render(<PeopleDirectory />);
  fireEvent.click(await screen.findByRole('button', { name: /Unnamed voices/ }));
  return screen.findByRole('group', { name: 'Voice in Renamed roadmap' });
}
const type = (row: HTMLElement, name: string) =>
  fireEvent.change(within(row).getByRole('combobox'), { target: { value: name } });
const confirm = (row: HTMLElement) =>
  fireEvent.click(within(row).getByRole('button', { name: 'Confirm' }));

it('names the checked recordings at once and leaves the unchecked one', async () => {
  const row = await open();
  expect(screen.getByText('Could not read 1 recording.')).toBeInTheDocument();
  expect(within(row).getByText(/audio until/)).toBeInTheDocument();
  fireEvent.click(within(row).getByRole('checkbox', { name: 'Include Budget' }));
  type(row, 'ana prado');
  confirm(row);
  await waitFor(() => expect(library.confirmSpeaker).toHaveBeenCalledTimes(2));
  expect(vi.mocked(library.confirmSpeaker).mock.calls.map(([job, , id]) => [job, id])).toEqual([
    ['j1', 'ana'],
    ['j2', 'ana'],
  ]);
  expect(library.createPerson).not.toHaveBeenCalled();
  expect(await screen.findByRole('group', { name: 'Voice in Budget' })).toBeInTheDocument();
  await waitFor(() =>
    expect(screen.queryByRole('group', { name: 'Voice in Renamed roadmap' })).toBeNull()
  );
});

it('offers the participants of the checked recordings', async () => {
  const row = await open();
  fireEvent.focus(within(row).getByRole('combobox'));
  expect(await within(row).findByRole('option', { name: /Bruno Example/ })).toBeInTheDocument();
  fireEvent.click(within(row).getByRole('checkbox', { name: 'Include Weekly' }));
  expect(within(row).queryByRole('option', { name: /Bruno Example/ })).toBeNull();
});

it('keeps what was named when one recording fails and creates the person once', async () => {
  const row = await open();
  vi.mocked(library.confirmSpeaker).mockImplementation(async (job) => {
    if (job === 'j2') throw new Error('disk full');
    settle(job);
  });
  type(row, 'Carla New');
  confirm(row);
  const rest = await screen.findByRole('group', { name: 'Voice in Weekly' });
  expect(await screen.findByRole('alert')).toBeInTheDocument();
  expect(library.confirmSpeaker).toHaveBeenCalledTimes(2);
  vi.mocked(library.confirmSpeaker).mockImplementation(async (job) => settle(job));
  type(rest, 'Carla New');
  confirm(rest);
  await waitFor(() => expect(screen.queryByRole('group', { name: 'Voice in Weekly' })).toBeNull());
  expect(library.createPerson).toHaveBeenCalledTimes(1);
});

it('marks a voice as not a participant and ends on the empty list', async () => {
  db = { ...db, groups: [[voice(4, 'Interview')]], skipped: 0 };
  render(<PeopleDirectory />);
  fireEvent.click(await screen.findByRole('button', { name: /Unnamed voices/ }));
  const row = await screen.findByRole('group', { name: 'Voice in Interview' });
  expect(within(row).queryByRole('checkbox')).toBeNull();
  fireEvent.click(within(row).getByRole('button', { name: 'Not a participant' }));
  expect(await screen.findByText(/No unnamed voices/)).toBeInTheDocument();
  expect(library.rejectSpeaker).toHaveBeenCalledWith(
    'j4',
    'speaker-0',
    expect.any(String),
    'output'
  );
});

it('says when a voice cannot be played', async () => {
  vi.mocked(library.detail).mockRejectedValue(new Error('gone'));
  const row = await open();
  fireEvent.click(within(row).getByRole('button', { name: 'Listen to Weekly' }));
  expect(await within(row).findByRole('alert')).toHaveTextContent('Could not play');
});

it('locks the old list when it cannot be reloaded after a failure', async () => {
  const row = await open();
  vi.mocked(library.confirmSpeaker).mockImplementation(async (job) => {
    if (job === 'j2') throw new Error('disk full');
    settle(job);
  });
  vi.mocked(library.voiceInbox).mockRejectedValue(new Error('busy'));
  type(row, 'ana prado');
  confirm(row);
  const retry = await screen.findByRole('button', { name: 'Try again' });
  expect(within(row).getByRole('button', { name: 'Confirm' })).toBeDisabled();
  expect(within(row).getByRole('button', { name: 'Not a participant' })).toBeDisabled();
  vi.mocked(library.voiceInbox).mockImplementation(async () => db);
  fireEvent.click(retry);
  const rest = await screen.findByRole('group', { name: 'Voice in Weekly' });
  type(rest, 'ana prado');
  await waitFor(() => expect(within(rest).getByRole('button', { name: 'Confirm' })).toBeEnabled());
});

it('stays reachable when no recording could be read', async () => {
  db = { ...db, groups: [], skipped: 2 };
  render(<PeopleDirectory />);
  fireEvent.click(await screen.findByRole('button', { name: /Unnamed voices/ }));
  expect(await screen.findByText('Could not read 2 recordings.')).toBeInTheDocument();
  expect(screen.queryByText(/No unnamed voices/)).toBeNull();
});

it('can name the unchecked recording that is left alone', async () => {
  const row = await open();
  fireEvent.click(within(row).getByRole('checkbox', { name: 'Include Renamed roadmap' }));
  type(row, 'ana prado');
  confirm(row);
  await waitFor(() =>
    expect(screen.queryByRole('checkbox', { name: 'Include Weekly' })).toBeNull()
  );
  const left = screen.getByRole('group', { name: 'Voice in Renamed roadmap' });
  type(left, 'ana prado');
  await waitFor(() => expect(within(left).getByRole('button', { name: 'Confirm' })).toBeEnabled());
  confirm(left);
  await waitFor(() =>
    expect(vi.mocked(library.confirmSpeaker).mock.calls.map(([job]) => job)).toEqual([
      'j2',
      'j3',
      'j1',
    ])
  );
});
