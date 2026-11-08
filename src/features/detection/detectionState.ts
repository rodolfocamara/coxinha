import { create } from 'zustand';
import { isTauri } from '@tauri-apps/api/core';
import { getCurrentWindow } from '@tauri-apps/api/window';
import type { ActiveCall, DetectionStatus } from '../../lib/bindings';

export const callKey = (call: ActiveCall) => `${call.pid}:${call.process_name}:${call.detected_at}`;

export async function focusMainWindow() {
  try {
    if (!isTauri()) return;
    const win = getCurrentWindow();
    await win.show();
    await win.unminimize();
    await win.setFocus();
  } catch {
    /* Window API unavailable outside desktop runtime. */
  }
}

export const useMeetingDetection = create<{
  enabled: boolean;
  status: DetectionStatus | null;
  failed: boolean;
  recording: boolean;
  dismissed: string[];
  /** UI selection for the next-call prompt, not call-lifecycle state. */
  recordedCallKey: string | null;
  alertedNextCallKeys: string[];
}>(() => ({
  enabled: false,
  status: null,
  failed: false,
  recording: false,
  dismissed: [],
  recordedCallKey: null,
  alertedNextCallKeys: [],
}));
