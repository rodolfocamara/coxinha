import { useEffect } from 'react';
import { useNavigate } from '@tanstack/react-router';
import { profileIsEmpty, weekContext, WEEK_ROUTE } from './weekContext';

let checked = false;

/**
 * Spec 0138 P1: once per profile, an empty profile opens on the week step.
 * The flag is written when the step opens, so it never opens by itself again.
 */
export function WeekContextGate() {
  const navigate = useNavigate();
  useEffect(() => {
    if (checked) return;
    // Module-level, so a remount (StrictMode included) never checks twice.
    checked = true;
    (async () => {
      const status = await weekContext.status();
      if (status.offered || !(await profileIsEmpty())) return;
      await weekContext.markOffered();
      await navigate({ to: WEEK_ROUTE });
    })().catch(() => {
      // Startup goes on without the offer; it stays reachable from Hoje.
    });
  }, [navigate]);
  return null;
}

/** Tests only: run the startup check again. */
export function resetWeekContextGateForTests() {
  checked = false;
}
