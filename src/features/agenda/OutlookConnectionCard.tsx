import { useState } from 'react';
import { useContextActions, copyContextText } from '../../components/ui/ContextMenu';
import { useTranslation } from 'react-i18next';
import { CalendarDays, Plug, RefreshCw, RotateCw, Unplug, X } from 'lucide-react';
import {
  Alert,
  Badge,
  Button,
  Card,
  CardBody,
  CardFooter,
  CardHeader,
  Field,
  Input,
} from '../../components/ui';
import type { OutlookConnection } from './useOutlookConnection';

type Props = {
  connection: OutlookConnection;
  /** Shown when connected; Settings uses it to reach the agenda. */
  onOpenAgenda?: () => void;
  titleId?: string;
};

/** Outlook account status and explicit actions (structure after Todoist's calendar settings). */
export function OutlookConnectionCard({ connection, onOpenAgenda, titleId }: Props) {
  const { t } = useTranslation();
  const c = connection;
  // Fields mount only on request so the default flow is just Connect (spec 0137).
  const [advanced, setAdvanced] = useState(false);
  const { snapshot, busy } = c;
  const hasCache = Boolean(snapshot.account || snapshot.syncedAt || snapshot.events.length);
  const status = c.connected ? 'connected' : c.needsReconnect ? 'reconnect' : 'disconnected';
  const context = useContextActions(() => [
    {
      id: 'outlook:status',
      label: t('contextMenu.copy'),
      run: () =>
        copyContextText([snapshot.account, status, snapshot.syncedAt].filter(Boolean).join(' · ')),
    },
    ...(c.connected
      ? [{ id: 'outlook:sync', label: t('outlook.sync'), disabled: busy, run: c.sync }]
      : [{ id: 'outlook:connect', label: t('outlook.connect'), disabled: busy, run: c.connect }]),
  ]);
  return (
    <Card
      {...context}
      aria-labelledby={titleId}
      aria-label={titleId ? undefined : t('outlook.connection')}
    >
      <CardHeader
        titleId={titleId}
        level={2}
        title={
          <span className="inline-flex items-center gap-2">
            <CalendarDays size={16} aria-hidden="true" />
            {t('outlook.title')}
          </span>
        }
        description={t('outlook.description')}
        actions={
          <Badge
            tone={
              status === 'connected' ? 'success' : status === 'reconnect' ? 'warning' : 'neutral'
            }
            dot
          >
            {status === 'connected'
              ? t('outlook.statusConnected')
              : status === 'reconnect'
                ? t('outlook.statusReconnect')
                : t('outlook.statusDisconnected')}
          </Badge>
        }
      />
      <CardBody className="space-y-4">
        {c.connected && snapshot.account && (
          <p className="truncate text-ui text-muted-foreground">
            {t('outlook.account', { account: snapshot.account })}
          </p>
        )}
        {c.connected && !snapshot.categoryAccess?.write && (
          <Alert
            tone="info"
            action={
              <Button
                size="sm"
                disabled={busy}
                onClick={c.connect}
                icon={<Plug size={14} aria-hidden="true" />}
              >
                {t('outlookCategories.reconnect')}
              </Button>
            }
          >
            {t('outlookCategories.cardNotice')}
          </Alert>
        )}
        {snapshot.syncedAt && (
          <p className="text-xs text-muted-foreground">
            {t('outlook.freshness', { date: new Date(snapshot.syncedAt).toLocaleString() })}
          </p>
        )}
        {!c.connected && (
          <>
            <p className="text-ui text-muted-foreground">{t('outlook.setup')}</p>
            <details open={advanced} onToggle={(e) => setAdvanced(e.currentTarget.open)}>
              <summary className="cursor-pointer text-ui text-muted-foreground hover:text-foreground">
                {t('outlook.advanced')}
              </summary>
              {advanced && (
                <div className="mt-4 space-y-3">
                  <p className="text-xs text-muted-foreground">{t('outlook.advancedHint')}</p>
                  <div className="grid gap-4 sm:grid-cols-2">
                    <Field label={t('outlook.clientId')}>
                      <Input
                        value={c.clientId}
                        placeholder={t('outlook.defaultPlaceholder')}
                        onChange={(e) => c.setClientId(e.target.value)}
                        disabled={busy}
                      />
                    </Field>
                    <Field label={t('outlook.tenant')}>
                      <Input
                        value={c.tenant}
                        placeholder={t('outlook.defaultPlaceholder')}
                        onChange={(e) => c.setTenant(e.target.value)}
                        disabled={busy}
                      />
                    </Field>
                  </div>
                  <p className="text-xs text-muted-foreground">{t('outlook.permissions')}</p>
                </div>
              )}
            </details>
          </>
        )}
        {busy && (
          <p role="status" className="text-ui text-muted-foreground">
            {t('outlook.working')}
          </p>
        )}
        {c.error && (
          <Alert
            tone="error"
            action={
              <Button size="sm" onClick={c.retry} icon={<RotateCw size={14} aria-hidden="true" />}>
                {t('settings.recovery.retry')}
              </Button>
            }
          >
            {c.error}
          </Alert>
        )}
      </CardBody>
      <CardFooter>
        {c.connecting && (
          <Button variant="ghost" onClick={c.cancel} icon={<X size={14} aria-hidden="true" />}>
            {t('outlook.cancel')}
          </Button>
        )}
        {(c.connected || hasCache) && (
          <Button
            variant="danger"
            disabled={busy}
            onClick={c.disconnect}
            icon={<Unplug size={14} aria-hidden="true" />}
          >
            {t('outlook.disconnect')}
          </Button>
        )}
        {c.connected ? (
          <>
            {onOpenAgenda && (
              <Button onClick={onOpenAgenda} icon={<CalendarDays size={14} aria-hidden="true" />}>
                {t('outlook.openAgenda')}
              </Button>
            )}
            <Button
              variant="primary"
              disabled={busy}
              onClick={c.sync}
              icon={<RefreshCw size={14} aria-hidden="true" />}
            >
              {t('outlook.sync')}
            </Button>
          </>
        ) : (
          <Button
            variant="primary"
            disabled={busy}
            onClick={c.connect}
            icon={<Plug size={14} aria-hidden="true" />}
          >
            {status === 'reconnect' ? t('outlook.reconnect') : t('outlook.connect')}
          </Button>
        )}
      </CardFooter>
    </Card>
  );
}
