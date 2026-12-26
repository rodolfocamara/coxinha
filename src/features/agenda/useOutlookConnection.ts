import { useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { open } from '@tauri-apps/plugin-shell';
import { calendar, emptyCalendar, onCalendarChanged, type CalendarSnapshot } from './calendar';
import { effectiveOutlookApp, saveOutlookApp, savedOutlookApp } from './outlookApp';

type Options = {
  /** Called after a connection or disconnection replaces the cached snapshot. */
  onReset?: () => void;
};

/**
 * Explicit Outlook connection state shared by Settings and Agenda. Opening a
 * view reads only the local cache; authorization starts from `connect` and an
 * unfinished attempt is cancelled when the view unmounts.
 */
export function useOutlookConnection({ onReset }: Options = {}) {
  const { t } = useTranslation();
  const mounted = useRef(true);
  const attempt = useRef<string | null>(null);
  useEffect(() => {
    mounted.current = true;
    return () => {
      mounted.current = false;
      if (attempt.current) void calendar.cancel(attempt.current).catch(() => undefined);
    };
  }, []);
  const [snapshot, setSnapshot] = useState<CalendarSnapshot>(emptyCalendar);
  const [error, setError] = useState('');
  const [retry, setRetry] = useState(0);
  const [needsReconnect, setNeedsReconnect] = useState(false);
  /** The shown error is the expired sign-in, which a later sync settles. */
  const expired = useRef(false);
  const [busy, setBusy] = useState(false);
  const [connecting, setConnecting] = useState(false);
  // Empty fields mean the built-in app registration (spec 0137).
  const [clientId, setClientId] = useState(() => savedOutlookApp().clientId);
  const [tenant, setTenant] = useState(() => savedOutlookApp().tenant);
  useEffect(() => {
    let active = true;
    calendar
      .status()
      .then((s) => {
        if (!active) return;
        setSnapshot(s);
        setNeedsReconnect(!!s.needsReconnect);
        if (!s.needsReconnect && expired.current) {
          expired.current = false;
          setError('');
        }
      })
      .catch(() => {
        if (active) setError(t('outlook.loadError'));
      });
    return () => {
      active = false;
    };
  }, [retry]);
  useEffect(() => onCalendarChanged(() => setRetry((value) => value + 1)), []);

  async function run(action: () => Promise<void>) {
    setBusy(true);
    expired.current = false;
    setError('');
    try {
      await action();
    } catch (e) {
      if (mounted.current) {
        const code = e instanceof Error ? e.message : String(e);
        expired.current = code === 'calendar.reconnect' || code === 'calendar.accountChanged';
        if (expired.current) setNeedsReconnect(true);
        setError(t(code.startsWith('calendar.') ? code : 'calendar.failed'));
      }
    } finally {
      if (mounted.current) {
        setBusy(false);
        setConnecting(false);
      }
    }
  }

  function authorize(directoryPhotos: boolean) {
    void run(async () => {
      saveOutlookApp({ clientId, tenant });
      const app = effectiveOutlookApp({ clientId, tenant });
      const auth = directoryPhotos
        ? await calendar.begin(app.clientId, app.tenant, true)
        : await calendar.begin(app.clientId, app.tenant);
      if (!mounted.current) {
        await calendar.cancel(auth.id);
        return;
      }
      attempt.current = auth.id;
      setConnecting(true);
      try {
        await open(auth.url);
        const next = await calendar.complete(auth.id);
        if (mounted.current && attempt.current === auth.id) {
          setSnapshot(next);
          setNeedsReconnect(false);
          attempt.current = null;
          onReset?.();
        }
      } catch (e) {
        await calendar.cancel(auth.id);
        throw e;
      }
    });
  }

  const connect = () => authorize(false);
  /** Spec 0117 P1: the only sign-in that asks for the directory photos permission. */
  const connectDirectoryPhotos = () => authorize(true);

  const sync = () => void run(async () => setSnapshot(await calendar.sync()));

  const disconnect = () =>
    void run(async () => {
      await calendar.disconnect();
      setSnapshot(emptyCalendar);
      setNeedsReconnect(false);
      onReset?.();
    });

  const cancel = () =>
    void calendar
      .cancel(attempt.current ?? undefined)
      .catch(() => setError(t('outlook.cancelError')));

  return {
    snapshot,
    error,
    setError,
    busy,
    connecting,
    needsReconnect,
    /** Connected and usable without a new authorization. */
    connected: Boolean(snapshot.account) && !needsReconnect,
    clientId,
    setClientId,
    tenant,
    setTenant,
    run,
    connect,
    connectDirectoryPhotos,
    sync,
    disconnect,
    cancel,
    retry: () => {
      setError('');
      setRetry((value) => value + 1);
    },
  };
}

export type OutlookConnection = ReturnType<typeof useOutlookConnection>;
