import { useEffect, useId, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { library, type AudioRetention as Retention } from './library';

/** Spec 0136: when this meeting's audio goes, and a switch to keep it. */
export function AudioRetention({
  meetingId,
  retention,
}: {
  meetingId: string;
  retention: Retention;
}) {
  const { t, i18n } = useTranslation();
  const id = useId();
  const [keep, setKeep] = useState(retention.keep);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    setKeep(retention.keep);
    setError(null);
  }, [meetingId, retention.keep]);
  const date = (seconds: number) =>
    new Intl.DateTimeFormat(i18n.language, { dateStyle: 'medium' }).format(
      new Date(seconds * 1000)
    );
  if (retention.removedAt != null) {
    return (
      <p className="text-xs text-muted-foreground">
        {t('audioRetention.removed', { date: date(retention.removedAt) })}
      </p>
    );
  }
  const removeAfter =
    keep || !retention.enabled || retention.processedSeenAt == null
      ? null
      : retention.processedSeenAt + retention.days * 86400;
  const line = keep
    ? t('audioRetention.kept')
    : !retention.enabled
      ? t('audioRetention.forever')
      : removeAfter == null
        ? t('audioRetention.afterProcessing', { count: retention.days })
        : t('audioRetention.until', { date: date(removeAfter) });
  return (
    <div className="flex flex-wrap items-center gap-x-4 gap-y-1 text-xs text-muted-foreground">
      <p id={`${id}-line`}>{line}</p>
      <label className="inline-flex items-center gap-2 text-foreground">
        <input
          type="checkbox"
          checked={keep}
          disabled={busy}
          aria-describedby={`${id}-line`}
          onChange={async (event) => {
            const next = event.target.checked;
            setBusy(true);
            setError(null);
            try {
              await library.keepAudio(meetingId, next);
              setKeep(next);
            } catch (e) {
              setError(String(e));
            } finally {
              setBusy(false);
            }
          }}
        />
        {t('audioRetention.keep')}
      </label>
      {error && (
        <p role="alert" className="text-destructive">
          {t('audioRetention.error', { error })}
        </p>
      )}
    </div>
  );
}
