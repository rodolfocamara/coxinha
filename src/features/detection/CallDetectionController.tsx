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
    const refresh = () => {
      const capture = useCaptureStore.getState();
      return refreshDetection(!capture.reachable || !!capture.status?.active);
    };
    const poll = async () => {
      await refresh();
      if (live) timer = setTimeout(() => void poll(), 3000);
    };
    void poll();
    const onRefresh = () => void refresh();
    window.addEventListener('coxinha:detection-refresh', onRefresh);
    return () => {
      window.removeEventListener('coxinha:detection-refresh', onRefresh);
      live = false;
      clearTimeout(timer);
    };
  }, []);
  return null;
}
