import { useEffect, useState } from 'react';
import { useCaptureStore } from '../capture/captureStore';
import type { Session } from '../sessions/sessions';
import { weekContext } from '../weekContext/weekContext';

const HIDDEN_KEY = 'welcome.hidden';

function readHidden() {
  try {
    return localStorage.getItem(HIDDEN_KEY) === '1';
  } catch {
    return false;
  }
}

export type WelcomeSteps = { week: boolean; outlook: boolean; record: boolean };

/**
 * Spec 0139 P1: which first-run steps are done and whether the panel shows.
 * `sessions` is null until the meeting list loads, so a slow load never
 * flashes the panel for a profile that already has meetings.
 */
export function useWelcome(sessions: Session[] | null, outlookConnected: boolean) {
  const [hidden, setHidden] = useState(readHidden);
  const [weekOpened, setWeekOpened] = useState<boolean | null>(null);
  const recording = useCaptureStore((s) => Boolean(s.status?.active));

  useEffect(() => {
    let active = true;
    weekContext
      .status()
      .then((status) => active && setWeekOpened(status.offered))
      // No backend (preview, older build): the step simply stays pending.
      .catch(() => active && setWeekOpened(false));
    return () => {
      active = false;
    };
  }, []);

  const steps: WelcomeSteps = {
    week: weekOpened === true,
    outlook: outlookConnected,
    record: (sessions?.length ?? 0) > 0,
  };
  const loaded = sessions !== null && weekOpened !== null;
  const pending = !steps.week || !steps.outlook || !steps.record;

  return {
    steps,
    recording,
    visible: loaded && !hidden && pending,
    markWeekOpened: () => {
      setWeekOpened(true);
      void weekContext.markOffered().catch(() => undefined);
    },
    hide: () => {
      try {
        localStorage.setItem(HIDDEN_KEY, '1');
      } catch {
        // Storage unavailable: hidden for this run only.
      }
      setHidden(true);
    },
  };
}
