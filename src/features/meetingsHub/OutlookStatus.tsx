import { useContextActions, copyContextText } from '../../components/ui/ContextMenu';
import { useTranslation } from 'react-i18next';
import { CalendarDays, RefreshCw, RotateCw, Settings2 } from 'lucide-react';
import { Button } from '../../components/ui';
import type { OutlookConnection } from '../agenda/useOutlookConnection';
import { clockTime } from './format';
import { dayKey } from '../sessions/sessionDates';

/** Outlook sync state and account entry, at the foot of the calendar rail. */
export function OutlookStatus({
  connection,
  onOpen,
}: {
  connection: OutlookConnection;
  onOpen: () => void;
}) {
  const { t, i18n } = useTranslation();
  const locale = i18n.resolvedLanguage ?? i18n.language;
  const k = (key: string, options?: Record<string, unknown>) => t(`meetingsHub.${key}`, options);
  const synced = connection.snapshot.syncedAt ? new Date(connection.snapshot.syncedAt) : null;
  const context = useContextActions(() => [
    { id: 'outlook:settings', label: t('contextMenu.configure'), run: onOpen },
    {
      id: 'outlook:copy',
      label: t('contextMenu.copy'),
      run: () =>
        copyContextText(
          [connection.snapshot.account, connection.snapshot.syncedAt, connection.error]
            .filter(Boolean)
            .join(' · ')
        ),
    },
    ...(connection.connected
      ? [
          {
            id: 'outlook:sync',
            label: k('outlookSync'),
            disabled: connection.busy,
            run: connection.sync,
          },
        ]
      : []),
  ]);
  const when = (date: Date) =>
    dayKey(date) === dayKey(new Date())
      ? clockTime(date, locale)
      : new Intl.DateTimeFormat(locale, { day: 'numeric', month: 'short' }).format(date);
  // Spec 0148 P3: the agenda is still on screen, but it stopped.
  if (connection.needsReconnect && synced && !connection.busy)
    return (
      <footer {...context} className="ch-outlook" data-stopped="" role="alert">
        <span className="min-w-0 flex-1 text-warning">
          {k('outlookStopped', { date: when(synced) })}
        </span>
        <Button variant="secondary" size="xs" onClick={onOpen}>
          {k('outlookReconnectShort')}
        </Button>
      </footer>
    );
  if (connection.error && !connection.busy)
    return (
      <footer {...context} className="ch-outlook" role="alert">
        <span className="min-w-0 flex-1 truncate text-warning" title={connection.error}>
          {connection.error}
        </span>
        <Button
          variant="ghost"
          size="xs"
          onClick={connection.retry}
          icon={<RotateCw size={14} aria-hidden="true" />}
        >
          {k('retry')}
        </Button>
        <Button
          variant="ghost"
          size="xs"
          iconOnly
          icon={<Settings2 size={13} aria-hidden="true" />}
          aria-label={k('outlookAccount')}
          title={k('outlookAccount')}
          onClick={onOpen}
        />
      </footer>
    );
  if (!connection.connected)
    return (
      <footer {...context} className="ch-outlook">
        <Button
          variant="ghost"
          size="sm"
          icon={<CalendarDays size={14} aria-hidden="true" />}
          onClick={onOpen}
        >
          {connection.needsReconnect ? k('outlookReconnect') : k('outlookConnect')}
        </Button>
      </footer>
    );
  return (
    <footer {...context} className="ch-outlook">
      <span className="mh-dot" data-tone="info" aria-hidden="true" />
      <span className="min-w-0 flex-1 truncate">
        {synced ? k('outlookSynced', { time: when(synced) }) : k('outlook')}
      </span>
      <Button
        variant="ghost"
        size="xs"
        iconOnly
        icon={<RefreshCw size={13} aria-hidden="true" />}
        aria-label={k('outlookSync')}
        title={k('outlookSync')}
        disabled={connection.busy}
        onClick={connection.sync}
      />
      <Button
        variant="ghost"
        size="xs"
        iconOnly
        icon={<Settings2 size={13} aria-hidden="true" />}
        aria-label={k('outlookAccount')}
        title={k('outlookAccount')}
        onClick={onOpen}
      />
    </footer>
  );
}
