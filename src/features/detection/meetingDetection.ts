import { invoke, isTauri } from '@tauri-apps/api/core';
import type { ActiveCall, DetectionStatus } from '../../lib/bindings';
import { callKey, sameCallProcess, focusMainWindow, useMeetingDetection } from './detectionState';
export { callKey, focusMainWindow, useMeetingDetection } from './detectionState';
export type { DetectionStatus } from '../../lib/bindings';
import {
  acceptAutoRecord,
  refreshAutoRecord,
  useAutoRecord,
  type AutoRecordStatus,
} from '../capture/autoRecord';

const legacyPreference = 'coxinha:meeting-detection';
// Reads and writes share one queue. A delayed read cannot undo a newer intent.
let pending: Promise<unknown> = Promise.resolve();
let revision = 0;
function request<T>(operation: () => Promise<T>) {
  const next = pending.catch(() => {}).then(operation);
  pending = next;
  return next;
}
export async function refreshDetection(recording: boolean) {
  if (!isTauri()) return;
  const observed = revision;
  try {
    let legacyEnabled: boolean | null = null;
    try {
      const saved = localStorage.getItem(legacyPreference);
      if (saved !== null) legacyEnabled = saved !== 'false';
    } catch {
      /* Backend defaults apply when browser storage is unavailable. */
    }
    const status = await request(() =>
      invoke<DetectionStatus>('call_detection_status', { legacyEnabled })
    );
    if (revision === observed) acceptDetectionStatus(status, recording);
  } catch {
    if (revision === observed) useMeetingDetection.setState({ failed: true });
  }
}
export async function setDetectionEnabled(enabled: boolean) {
  const observed = ++revision;
  try {
    const status = await request(() =>
      invoke<DetectionStatus>('set_call_detection_enabled', { enabled })
    );
    if (revision === observed)
      acceptDetectionStatus(status, useMeetingDetection.getState().recording);
    await refreshAutoRecord();
  } catch {
    if (revision === observed) useMeetingDetection.setState({ failed: true });
  }
}
export function dismissCall(key: string) {
  useMeetingDetection.setState((s) => ({
    dismissed: [...s.dismissed.filter((k) => k !== key), key].slice(-64),
  }));
}
export async function trackRecordedCall(call: ActiveCall) {
  const key = callKey(call);
  useMeetingDetection.setState((s) => ({
    recording: true,
    dismissed: [...s.dismissed.filter((k) => k !== key), key].slice(-64),
  }));
  // Capture is already acknowledged; a failed association cannot undo ownership.
  if (isTauri()) acceptAutoRecord(await invoke<AutoRecordStatus>('auto_record_follow', { call }));
}

export function acceptDetectionStatus(status: DetectionStatus, recording: boolean) {
  // Compatibility mirror for older binaries. This backend ignores it after migration.
  try {
    const value = String(status.enabled);
    if (localStorage.getItem(legacyPreference) !== value)
      localStorage.setItem(legacyPreference, value);
  } catch {
    /* Backend persistence remains authoritative. */
  }
  const keys = new Set(status.calls.map(callKey));
  let shouldFocus = false;
  useMeetingDetection.setState((s) => {
    const dismissed = s.dismissed.filter((k) => keys.has(k));
    const followed = useAutoRecord.getState().status?.binding?.calls;
    const next =
      recording && status.enabled && !status.unavailable && followed?.length
        ? status.calls.filter(
            (c) => !followed.some((f) => sameCallProcess(f, c)) && !dismissed.includes(callKey(c))
          )
        : [];
    const alertedNextCallKeys = s.alertedNextCallKeys.filter((k) => keys.has(k));
    for (const call of next) {
      const key = callKey(call);
      if (!alertedNextCallKeys.includes(key)) {
        alertedNextCallKeys.push(key);
        shouldFocus = true;
      }
    }
    return {
      status,
      enabled: status.enabled,
      recording,
      failed: false,
      dismissed,
      alertedNextCallKeys,
    };
  });
  if (shouldFocus) void focusMainWindow();
}
