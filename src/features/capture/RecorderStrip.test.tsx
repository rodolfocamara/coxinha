import { act, cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { invoke } from '@tauri-apps/api/core';
import { WindowChromeProvider } from '../../components/AppShell/WindowChrome';
import i18n from '../../lib/i18n';
import type { ActiveCall } from '../../lib/bindings';
import { useDirectCapture } from '../detection/directCapture';
import { acceptDetectionStatus, callKey, useMeetingDetection } from '../detection/meetingDetection';
import { acceptAutoRecord, useAutoRecord, type AutoRecordStatus } from './autoRecord';
import { initialCaptureState, useCaptureStore } from './captureStore';
import { useLiveStatus } from './live';
import { RecorderStrip, formatElapsed } from './RecorderStrip';

const { navigate, createSession, library, windowBridge } = vi.hoisted(() => ({
  navigate: vi.fn(),
  createSession: vi.fn(),
  library: {
    available: () => true,
    status: vi.fn(),
    start: vi.fn(),
    pause: vi.fn(),
    stop: vi.fn(),
    sources: vi.fn(),
  },
  windowBridge: {
    isMaximized: vi.fn(async () => false),
    isFullscreen: vi.fn(async () => false),
    onResized: vi.fn(async () => () => {}),
    startDragging: vi.fn(async () => {}),
    toggleMaximize: vi.fn(async () => {}),
    show: vi.fn(async () => undefined),
    unminimize: vi.fn(async () => undefined),
    setFocus: vi.fn(async () => undefined),
  },
}));
vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn(), isTauri: () => true }));
vi.mock('@tauri-apps/api/window', () => ({ getCurrentWindow: () => windowBridge }));
vi.mock('@tanstack/react-router', () => ({ useNavigate: () => navigate }));
vi.mock('../sessions/sessions', async () => {
  const { create } = await import('zustand');
  return {
    sessions: { create: createSession },
    sessionListCache: create(() => ({ data: [], isError: false, updatedAt: 0 })),
  };
});
vi.mock('../meetings/library', () => ({ library }));

const call = {
  app_name: 'Microsoft Teams',
  process_name: 'teams',
  pid: 42,
  is_browser: false,
  detected_at: '2026-10-25T22:00:00Z',
} as ActiveCall;
const detection = { enabled: true, supported: true, unavailable: false, calls: [call] };
const meter = { peak: 0.2, lastBlockMs: 10, error: null };
const live = (paused = false) => ({
  active: { meetingId: 'm1', paused, elapsedMs: 724_000, mic: meter, output: meter },
  error: null,
});
const idle = { active: null, error: null };

function backendStatus(reason: 'call' | 'silence' | null): AutoRecordStatus {
  return {
    settings: {
      enabled: false,
      detectionEnabled: true,
      stopWhenCallEnds: false,
      micSource: null,
      outputSource: null,
    },
    binding: { sessionId: null, meetingId: 'm1', calls: [call], keep: false },
    stopInMs: null,
    ended: null,
    prompt: reason ? { meetingId: 'm1', call, reason } : null,
  };
}

beforeEach(async () => {
  await i18n.changeLanguage('en');
  vi.clearAllMocks();
  localStorage.clear();
  useCaptureStore.setState({ ...initialCaptureState });
  useLiveStatus.setState({ snapshot: null });
  useMeetingDetection.setState({
    enabled: true,
    status: null,
    failed: false,
    recording: false,
    dismissed: [],
    alertedNextCallKeys: [],
  });
  useDirectCapture.setState({ busy: false, attempt: null, error: null, receipt: null });
  library.sources.mockResolvedValue([
    { name: 'mic', description: 'Mic', monitor: false, is_default: true },
    { name: 'output', description: 'Out', monitor: true, is_default: true },
  ]);
  library.stop.mockResolvedValue(idle);
  library.pause.mockResolvedValue(live(true));
  createSession.mockResolvedValue({ id: 'new-session' });
  vi.mocked(invoke).mockResolvedValue(live());
  useAutoRecord.setState({ status: null, stopAt: null });
});
afterEach(() => cleanup());

it('formats elapsed time with hours only when needed', () => {
  expect(formatElapsed(724_000)).toBe('12:04');
  expect(formatElapsed(3_725_000)).toBe('1:02:05');
});

it('idle offers to record and no capture controls (spec 0121)', () => {
  render(<RecorderStrip />);
  expect(screen.getByRole('button', { name: 'Record' })).toBeEnabled();
  expect(screen.queryByRole('button', { name: /Stop and save/ })).toBeNull();
  expect(screen.queryByRole('button', { name: /Pause/ })).toBeNull();
});

it('detection and dismissal never start capture; dismissal survives remount', () => {
  acceptDetectionStatus(detection, false);
  const view = render(<RecorderStrip />);
  expect(screen.getByRole('status')).toHaveTextContent('Call in Microsoft Teams');
  const gap = screen.getByTestId('window-drag-region');
  for (const button of screen.getAllByRole('button')) {
    expect(gap.compareDocumentPosition(button) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  }
  fireEvent.click(screen.getByRole('button', { name: 'Ignore' }));
  expect(screen.queryByText('Call in Microsoft Teams')).toBeNull();
  view.unmount();
  render(<RecorderStrip />);
  expect(screen.queryByText('Call in Microsoft Teams')).toBeNull();
  expect(createSession).not.toHaveBeenCalled();
  // Only the calendar cache is read, to suggest the meeting.
  expect(vi.mocked(invoke).mock.calls.filter(([name]) => name !== 'calendar_status')).toEqual([]);
});

it('one click records a detected call with default devices, without navigating', async () => {
  acceptDetectionStatus(detection, false);
  render(<RecorderStrip />);
  await waitFor(() => expect(screen.getByRole('button', { name: 'Record' })).toBeEnabled());
  expect(screen.getByTestId('record-target')).toHaveTextContent('Record without a meeting');
  fireEvent.click(screen.getByRole('button', { name: 'Record' }));
  await waitFor(() =>
    expect(invoke).toHaveBeenCalledWith('library_start_session', {
      sessionId: 'new-session',
      micSource: 'mic',
      outputSource: 'output',
    })
  );
  expect(createSession).toHaveBeenCalledTimes(1);
  expect(navigate).not.toHaveBeenCalled();
  expect(useMeetingDetection.getState().dismissed).toContain(callKey(call));
  expect(await screen.findByText('Recording 12:04')).toBeVisible();
  expect(screen.getByRole('button', { name: /Meeting in Microsoft Teams/ })).toBeVisible();
});

it('recording exposes pause and stop, and paused offers resume', async () => {
  useCaptureStore.setState({ status: live() });
  render(<RecorderStrip />);
  expect(screen.getByRole('status')).toHaveTextContent('Recording 12:04');
  fireEvent.click(screen.getByRole('button', { name: 'Pause' }));
  await waitFor(() => expect(library.pause).toHaveBeenCalledWith(true));
  expect(await screen.findByText('Paused 12:04')).toBeVisible();
  fireEvent.click(screen.getByRole('button', { name: 'Stop and save' }));
  await waitFor(() => expect(library.stop).toHaveBeenCalledOnce());
  expect(await screen.findByRole('button', { name: 'Record' })).toBeEnabled();
});

it('renders a backend call-end prompt without focusing the window again', async () => {
  useCaptureStore.setState({ status: live() });
  acceptDetectionStatus(detection, true);
  render(<RecorderStrip />);
  act(() => acceptAutoRecord(backendStatus('call')));
  expect(windowBridge.setFocus).not.toHaveBeenCalled();
  expect(screen.getByRole('alert')).toHaveTextContent('The Microsoft Teams call ended');
  fireEvent.click(screen.getByRole('button', { name: 'Stop and save' }));
  await waitFor(() => expect(library.stop).toHaveBeenCalledOnce());
});

it('a new episode from the followed process is a reconnect, not a next-call prompt', () => {
  useCaptureStore.setState({ status: live() });
  useAutoRecord.setState({ status: backendStatus(null) });
  const reconnect = { ...call, detected_at: '2026-10-25T23:00:00Z' };
  acceptDetectionStatus({ ...detection, calls: [reconnect] }, true);
  render(<RecorderStrip />);
  expect(screen.queryByRole('alert')).toBeNull();
  expect(windowBridge.setFocus).not.toHaveBeenCalled();
});

it('offers to record a back-to-back call as a new meeting', async () => {
  useAutoRecord.setState({ status: backendStatus(null) });
  useCaptureStore.setState({ status: live() });
  acceptDetectionStatus(detection, true);
  render(<RecorderStrip />);
  const second = { ...call, pid: 99, detected_at: '2026-10-25T23:00:00Z' };
  act(() => acceptDetectionStatus({ ...detection, calls: [second] }, true));
  expect(await screen.findByRole('alert')).toHaveTextContent('New call in Microsoft Teams');
  library.stop.mockImplementation(async () => {
    useCaptureStore.setState({ status: idle });
    return idle;
  });
  fireEvent.click(screen.getByRole('button', { name: 'Record the new one' }));
  await waitFor(() => expect(library.stop).toHaveBeenCalledOnce());
  await waitFor(() => expect(createSession).toHaveBeenCalledOnce());
});

const processing = {
  active: null,
  error: null,
  processing: { meetingId: 'm0', job: 'j', phase: 'inference' },
};

it('shows processing as a secondary line and records a new meeting at once', async () => {
  useCaptureStore.setState({ status: processing });
  render(<RecorderStrip />);
  expect(screen.getByRole('status')).toHaveTextContent('Transcribing');
  expect(screen.getByText(/continues in the background/)).toBeVisible();
  fireEvent.click(screen.getByRole('button', { name: 'Record' }));
  await waitFor(() =>
    expect(invoke).toHaveBeenCalledWith('library_start_session', {
      sessionId: 'new-session',
      micSource: 'mic',
      outputSource: 'output',
    })
  );
  expect(useCaptureStore.getState().failure).toBeNull();
  expect(await screen.findByText('Recording 12:04')).toBeVisible();
});

it('a detected call keeps its prompt while processing runs', () => {
  useCaptureStore.setState({ status: processing });
  acceptDetectionStatus(detection, false);
  render(<RecorderStrip />);
  expect(screen.getByText('Call in Microsoft Teams')).toBeVisible();
  expect(screen.getByText('Transcribing')).toBeVisible();
  expect(screen.getByRole('button', { name: 'Record' })).toBeVisible();
});

it("names the previous meeting's live transcript, never the live one", () => {
  useLiveStatus.setState({
    snapshot: { meeting: 'm0', state: 'draining', error: null, behindMs: 9000, queued: [] },
  });
  const view = render(<RecorderStrip />);
  expect(screen.getByText('Transcribing the previous meeting')).toBeVisible();
  expect(screen.getByRole('button', { name: 'Record' })).toBeVisible();
  view.unmount();
  useLiveStatus.setState({
    snapshot: { meeting: 'm1', state: 'running', error: null, behindMs: 0, queued: [] },
  });
  useCaptureStore.setState({ status: live() });
  render(<RecorderStrip />);
  expect(screen.queryByText('Transcribing the previous meeting')).toBeNull();
});

it('shows an interrupted capture once and lets the user dismiss it', () => {
  useCaptureStore.setState({ status: { active: null, error: 'capture interrupted' } });
  render(<RecorderStrip />);
  expect(screen.getByRole('alert')).toHaveTextContent('Recording interrupted');
  fireEvent.click(screen.getByRole('button', { name: 'Dismiss notice' }));
  expect(screen.queryByText('Recording interrupted')).toBeNull();
});

it('explains a failed start without devices', () => {
  useCaptureStore.setState({ failure: 'devicesMissing' });
  render(<RecorderStrip />);
  expect(screen.getByRole('alert')).toHaveTextContent('No microphone or computer audio found.');
});

it('records into the calendar meeting under way, and the arrow offers recording alone', async () => {
  const now = Date.now();
  const at = (minutes: number) => new Date(now + minutes * 60_000).toISOString();
  const roadmap = {
    id: 'e-roadmap',
    title: 'Roadmap with Ana',
    startsAt: at(-5),
    endsAt: at(55),
    cancelled: false,
    allDay: false,
    attendees: [{ name: 'Ana', email: 'ana@example.com' }],
  };
  const lunch = {
    ...roadmap,
    id: 'e-lunch',
    title: 'Lunch',
    startsAt: at(10),
    endsAt: at(70),
    attendees: [],
  };
  vi.mocked(invoke).mockImplementation(async (command: string) => {
    if (command === 'calendar_status')
      return { account: 'me@example.com', syncedAt: null, events: [lunch, roadmap] };
    return live();
  });
  acceptDetectionStatus(detection, false);
  render(<RecorderStrip />);
  await waitFor(() =>
    expect(screen.getByTestId('record-target')).toHaveTextContent('Roadmap with Ana')
  );
  fireEvent.click(screen.getByRole('button', { name: 'Which meeting to record into' }));
  const items = screen.getAllByRole('menuitemradio');
  expect(items.map((i) => i.getAttribute('aria-checked'))).toEqual(['true', 'false', 'false']);
  expect(items[0]).toHaveTextContent('Roadmap with Ana');
  expect(items[1]).toHaveTextContent('Lunch');
  fireEvent.click(items[2]);
  expect(screen.getByTestId('record-target')).toHaveTextContent('Record without a meeting');
  fireEvent.click(screen.getByRole('button', { name: 'Record' }));
  await waitFor(() => expect(createSession).toHaveBeenCalledOnce());
  expect(createSession.mock.calls[0][0]).toMatchObject({
    title: 'Meeting in Microsoft Teams',
    starts_at: null,
  });
});

it('says when the call went silent, and keeps recording on request', async () => {
  useCaptureStore.setState({ status: live() });
  acceptDetectionStatus(detection, true);
  acceptAutoRecord(backendStatus('silence'));
  vi.mocked(invoke).mockResolvedValue(backendStatus(null));
  render(<RecorderStrip />);
  expect(screen.getByRole('alert')).toHaveTextContent(
    'No one has spoken in the Microsoft Teams call for 2 minutes. Did it end?'
  );
  fireEvent.click(screen.getByRole('button', { name: 'Keep recording' }));
  await waitFor(() => expect(useAutoRecord.getState().status?.prompt).toBeNull());
});

it('drags labels and gaps but keeps the meeting and all controls independently clickable', async () => {
  useCaptureStore.setState({
    status: live(),
    liveSession: { sessionId: 's1', title: 'Design review' },
  });
  const { container } = render(
    <WindowChromeProvider>
      <RecorderStrip />
    </WindowChromeProvider>
  );
  const title = screen.getByText('Design review');
  const gap = screen.getByTestId('window-drag-region');
  expect(container.querySelector('.cx-searchbar kbd')).toBeNull();
  expect(container.querySelector('.cx-brand-logo')).toHaveAttribute('draggable', 'false');
  const press = { button: 0, detail: 1 };
  for (const target of [
    screen.getByText('Coxinha'),
    screen.getByRole('status'),
    title,
    gap,
    container.querySelector('header')!,
  ]) {
    expect(fireEvent.mouseDown(target, press)).toBe(false);
  }
  fireEvent.mouseDown(title, { button: 2, detail: 1 });
  fireEvent.mouseDown(title, { button: 0, detail: 2 });
  for (const button of screen.getAllByRole('button')) {
    expect(gap.compareDocumentPosition(button) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    fireEvent.mouseDown(button.querySelector('svg') ?? button, press);
  }
  expect(windowBridge.startDragging).toHaveBeenCalledTimes(5);
  expect(windowBridge.toggleMaximize).toHaveBeenCalledOnce();
  expect(navigate).not.toHaveBeenCalled();
  fireEvent.click(screen.getByRole('button', { name: /Design review/ }));
  expect(navigate).toHaveBeenCalledWith({
    to: '/meetings/$sessionId',
    params: { sessionId: 's1' },
  });
});
