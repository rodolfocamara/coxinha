import { useCallback, useEffect, useRef, useState } from 'react';
import { library, type VoiceInboxData } from '../meetings/library';

/** Spec 0149: reloads with `version` and keeps the last list meanwhile. */
export function useVoiceInbox(version: unknown) {
  const [data, setData] = useState<VoiceInboxData | null>(null);
  const [failed, setFailed] = useState(false);
  const [loading, setLoading] = useState(true);
  const latest = useRef(0);
  const reload = useCallback(async () => {
    const mine = ++latest.current;
    setLoading(true);
    try {
      const next = await library.voiceInbox();
      if (mine !== latest.current) return;
      setData(next);
      setFailed(false);
    } catch {
      if (mine === latest.current) setFailed(true);
    } finally {
      if (mine === latest.current) setLoading(false);
    }
  }, []);
  useEffect(() => {
    if (library.available()) void reload();
  }, [version, reload]);
  useEffect(
    () => () => {
      latest.current++;
    },
    []
  );
  return { data, failed, loading, reload };
}
