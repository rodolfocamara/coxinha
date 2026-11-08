import { useEffect } from 'react';
import { isTauri } from '@tauri-apps/api/core';
import { useCaptureStore } from '../capture/captureStore';
import { refreshDetection } from './meetingDetection';

/** Reads backend preferences/status; never writes a boot-time preference. */
export function CallDetectionController() {
  useEffect(() => {
    if (!isTauri()) return;
    let live = true;
    let timer: ReturnType<typeof setTimeout> | undefined;
    const poll = async () => {
      const capture = useCaptureStore.getState();
      await refreshDetection(!capture.reachable || !!capture.status?.active);
      if (live) timer = setTimeout(() => void poll(), 3000);
    };
    void poll();
    return () => {
      live = false;
      clearTimeout(timer);
    };
  }, []);
  return null;
}
