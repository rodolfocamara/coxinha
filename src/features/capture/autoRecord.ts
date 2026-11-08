import { create } from 'zustand';
import { invoke, isTauri } from '@tauri-apps/api/core';
import type { AutoRecordStatus, Settings as AutoRecordSettings } from '../../lib/bindings';
export type { AutoRecordStatus, Settings as AutoRecordSettings } from '../../lib/bindings';
import { callKey, focusMainWindow, useMeetingDetection } from '../detection/detectionState';

/** `stopAt` is local wall time, so the countdown ticks between backend reads. */
export const useAutoRecord = create<{
  status: AutoRecordStatus | null;
  stopAt: number | null;
  /** The ended line the owner closed. */
  dismissedEnded: string | null;
}>(() => ({ status: null, stopAt: null, dismissedEnded: null }));

export function acceptAutoRecord(status: AutoRecordStatus) {
  const previous = useAutoRecord.getState().status?.prompt;
  if (
    status.prompt &&
    (!previous ||
      previous.meetingId !== status.prompt.meetingId ||
      previous.reason !== status.prompt.reason ||
      callKey(previous.call) !== callKey(status.prompt.call))
  )
    void focusMainWindow();
  useMeetingDetection.setState({ enabled: status.settings.detectionEnabled });
  useAutoRecord.setState({
    status,
    stopAt: status.stopInMs === null ? null : Date.now() + status.stopInMs,
  });
}

export async function refreshAutoRecord() {
  if (!isTauri()) return;
  try {
    acceptAutoRecord(await invoke<AutoRecordStatus>('auto_record_status'));
  } catch {
    /* Older backend or unavailable: auto-record simply stays hidden. */
  }
}

export async function updateAutoRecord(next: Partial<AutoRecordSettings>) {
  const current = useAutoRecord.getState().status?.settings;
  if (!current) return;
  try {
    acceptAutoRecord(
      await invoke<AutoRecordStatus>('set_auto_record', { settings: { ...current, ...next } })
    );
  } catch {
    useMeetingDetection.setState({ failed: true });
  }
}

/** "Continuar gravando": the end of these calls no longer stops the capture. */
export async function keepAutoRecording() {
  acceptAutoRecord(await invoke<AutoRecordStatus>('auto_record_keep'));
}

/** The pending automatic stop for the live capture, if one is counting down. */
export function useAutoStop() {
  const binding = useAutoRecord((s) => s.status?.binding ?? null);
  const stopAt = useAutoRecord((s) => s.stopAt);
  return binding && stopAt !== null ? { binding, stopAt } : null;
}

export async function acknowledgeCallEnded() {
  try {
    acceptAutoRecord(await invoke<AutoRecordStatus>('auto_record_acknowledge'));
  } catch {
    useMeetingDetection.setState({ failed: true });
  }
}

/** Spec 0118 P3: the recording that stopped with its call, until dismissed. */
export function useEndedWithCall() {
  return useAutoRecord((s) =>
    s.status?.ended && s.status.ended.meetingId !== s.dismissedEnded ? s.status.ended : null
  );
}

export function dismissEndedWithCall() {
  useAutoRecord.setState((s) => ({ dismissedEnded: s.status?.ended?.meetingId ?? null }));
}
