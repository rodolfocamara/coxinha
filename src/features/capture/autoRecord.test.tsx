import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { invoke } from '@tauri-apps/api/core';
import i18n from '../../lib/i18n';
import type { ActiveCall } from '../../lib/bindings';
import { acceptDetectionStatus, useMeetingDetection } from '../detection/meetingDetection';
import { CallDetectionController } from '../detection/CallDetectionController';
import { AutoRecordSettings } from '../detection/AutoRecordSettings';
import { useAutoRecord, type AutoRecordStatus } from './autoRecord';
import { chooseDevices } from './captureActions';
import { initialCaptureState, useCaptureStore } from './captureStore';
import { RecorderStrip } from './RecorderStrip';

const { navigate } = vi.hoisted(() => ({ navigate: vi.fn() }));
vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn(), isTauri: () => true }));
vi.mock('@tauri-apps/api/window', () => ({
  getCurrentWindow: () => ({ show: vi.fn(), unminimize: vi.fn(), setFocus: vi.fn() }),
}));
vi.mock('@tanstack/react-router', () => ({ useNavigate: () => navigate }));
vi.mock(import('../../components/AppShell/WindowChrome'), async (original) => ({
  ...(await original()),
  WindowChrome: ({ children }: { children?: React.ReactNode }) => <div>{children}</div>,
}));
vi.mock('../sessions/sessions', async () => {
  const { create } = await import('zustand');
  return {
    sessions: { create: vi.fn() },
    sessionListCache: create(() => ({
      data: [{ id: 's-done', meeting_id: 'm-done', title: 'Project Atlas' }],
      isError: false,
      updatedAt: 0,
    })),
  };
});

const call = {
  app_name: 'Microsoft Teams',
  process_name: 'teams',
  pid: 42,
  is_browser: false,
  detected_at: '2026-10-31T13:00:00Z',
} as ActiveCall;
const meter = { peak: 0.2, lastBlockMs: 10, error: null };
const settings = {
  detectionEnabled: true,
  enabled: true,
  stopWhenCallEnds: true,
  micSource: null,
  outputSource: null,
};
const status = (over: Partial<AutoRecordStatus> = {}): AutoRecordStatus => ({
  settings,
  binding: { sessionId: 's1', meetingId: 'm1', calls: [call], keep: false },
  stopInMs: null,
  ended: null,
  prompt: null,
  ...over,
});

beforeEach(async () => {
  await i18n.changeLanguage('pt-BR');
  vi.clearAllMocks();
  localStorage.clear();
  useCaptureStore.setState({
    ...initialCaptureState,
    status: {
      active: { meetingId: 'm1', paused: false, elapsedMs: 600_000, mic: meter, output: meter },
      error: null,
    },
  });
  useAutoRecord.setState({ status: null, stopAt: null, dismissedEnded: null });
  useMeetingDetection.setState({
    enabled: true,
    status: { enabled: true, supported: true, unavailable: false, calls: [] },
    failed: false,
    recording: false,
    dismissed: [],
    alertedNextCallKeys: [],
  });
});
afterEach(() => cleanup());

it('counts down the automatic stop and lets the user keep recording', async () => {
  useAutoRecord.setState({ status: status({ stopInMs: 18_000 }), stopAt: Date.now() + 18_000 });
  vi.mocked(invoke).mockResolvedValue(status({ binding: { ...status().binding!, keep: true } }));
  render(<RecorderStrip />);
  expect(screen.getByRole('alert')).toHaveTextContent('A chamada no Microsoft Teams terminou');
  expect(screen.getByText(/parando sozinho em 0:1[89]/)).toBeVisible();
  expect(screen.getByRole('button', { name: 'Parar agora' })).toBeVisible();
  fireEvent.click(screen.getByRole('button', { name: 'Continuar gravando' }));
  await waitFor(() => expect(invoke).toHaveBeenCalledWith('auto_record_keep'));
  expect(await screen.findByText('Gravando 10:00')).toBeVisible();
});

it('renders only the backend prompt, independently of detection polls', () => {
  useAutoRecord.setState({ status: status({ prompt: { meetingId: 'm1', call, reason: 'call' } }) });
  acceptDetectionStatus({ enabled: true, supported: true, unavailable: false, calls: [] }, true);
  render(<RecorderStrip />);
  expect(screen.getByRole('alert')).toHaveTextContent('A chamada no Microsoft Teams terminou');
});

it('turning auto-record on updates detection through its canonical backend status', async () => {
  let saved: AutoRecordStatus['settings'] = {
    ...settings,
    enabled: false,
    detectionEnabled: false,
  };
  useMeetingDetection.setState({ enabled: false });
  useAutoRecord.setState({ status: status({ settings: saved }) });
  vi.mocked(invoke).mockImplementation(async (cmd, args) => {
    if (cmd === 'set_call_detection_enabled') {
      saved = { ...saved, enabled: false, detectionEnabled: false };
      return { enabled: false, supported: true, unavailable: false, calls: [] };
    }
    if (cmd === 'call_detection_status')
      return { enabled: saved.detectionEnabled, supported: true, unavailable: false, calls: [] };
    if (cmd === 'set_auto_record')
      saved = {
        ...saved,
        ...(args as { settings: Partial<AutoRecordStatus['settings']> }).settings,
        detectionEnabled: true,
      };
    return status({ settings: saved });
  });
  render(
    <>
      <CallDetectionController />
      <AutoRecordSettings />
    </>
  );
  expect(
    screen.getByText('Ligar a gravação automática também liga o aviso de chamadas.')
  ).toBeVisible();
  fireEvent.click(screen.getByRole('checkbox', { name: 'Gravar chamadas automaticamente' }));
  await waitFor(() =>
    expect(invoke).toHaveBeenCalledWith('set_auto_record', { settings: { enabled: true } })
  );
  await waitFor(() => expect(useMeetingDetection.getState().enabled).toBe(true));
  const { setDetectionEnabled } = await import('../detection/meetingDetection');
  await setDetectionEnabled(false);
  expect(saved.detectionEnabled).toBe(false);
  expect(saved.enabled).toBe(false);
  expect(useMeetingDetection.getState().enabled).toBe(false);
});

it('device choices reach the backend so automatic captures use them', async () => {
  useAutoRecord.setState({ status: status() });
  vi.mocked(invoke).mockResolvedValue(status());
  chooseDevices({ mic: 'usb-headset' });
  await waitFor(() =>
    expect(invoke).toHaveBeenCalledWith('set_auto_record', {
      settings: { micSource: 'usb-headset' },
    })
  );
});

it('a recording started by hand counts down too, with automatic recording off', () => {
  const manual = status({
    settings: { ...settings, enabled: false },
    binding: { sessionId: null, meetingId: 'm1', calls: [call], keep: false },
    stopInMs: 45_000,
  });
  useAutoRecord.setState({ status: manual, stopAt: Date.now() + 45_000 });
  render(<RecorderStrip />);
  expect(screen.getByRole('alert')).toHaveTextContent('A chamada no Microsoft Teams terminou');
  expect(screen.getByText(/parando sozinho em 0:4[45]/)).toBeVisible();
});

it('after stopping with the call the strip says so, links the recording and can be closed', () => {
  useCaptureStore.setState({ status: { active: null, error: null } });
  useAutoRecord.setState({
    status: status({ binding: null, ended: { meetingId: 'm-done', app: 'Google Chrome' } }),
  });
  render(<RecorderStrip />);
  expect(screen.getByText('Gravação encerrada')).toBeVisible();
  expect(screen.getByText('O Coxinha parou junto com a chamada no Google Chrome.')).toBeVisible();
  expect(screen.getByRole('button', { name: 'Gravar' })).toBeEnabled();
  fireEvent.click(screen.getByRole('button', { name: 'Abrir a reunião' }));
  expect(navigate).toHaveBeenCalledWith({
    to: '/meetings/$sessionId',
    params: { sessionId: 's-done' },
  });
  fireEvent.click(screen.getByRole('button', { name: 'Dispensar aviso' }));
  expect(screen.queryByText('Gravação encerrada')).toBeNull();
});

it('renders backend silence prompts while automatic stopping follows the call', () => {
  useAutoRecord.setState({
    status: status({ prompt: { meetingId: 'm1', call, reason: 'silence' } }),
  });
  render(<RecorderStrip />);
  expect(screen.getByRole('alert')).toHaveTextContent('há 2 minutos');
});

it('the stop-with-the-call switch shows with automatic recording off', () => {
  useAutoRecord.setState({ status: status({ settings: { ...settings, enabled: false } }) });
  render(<AutoRecordSettings />);
  expect(screen.getByRole('checkbox', { name: 'Parar quando a chamada terminar' })).toBeChecked();
});
