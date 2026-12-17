import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { invoke, isTauri } from '@tauri-apps/api/core';
import { open } from '@tauri-apps/plugin-shell';
import { Smartphone } from 'lucide-react';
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

const providers = ['onedrive', 'google', 'webdav'] as const;
type Provider = (typeof providers)[number];
type Status = { connected: boolean; failed: boolean; provider?: Provider };
type Pair = { qr: string; text: string };
const send = <T = Status,>(action: string, value = '') =>
  invoke<T>('recorder_delivery', { action, value });

export function RecorderDelivery() {
  const { t } = useTranslation();
  const [status, setStatus] = useState<Status>({ connected: false, failed: false });
  const [client, setClient] = useState('');
  const [code, setCode] = useState('');
  const [provider, setProvider] = useState<Provider>('onedrive');
  const [user, setUser] = useState('');
  const [password, setPassword] = useState('');
  const dav = provider === 'webdav';
  const preset = dav
    ? ''
    : (provider === 'google'
        ? import.meta.env.VITE_RECORDER_GOOGLE_CLIENT_ID
        : import.meta.env.VITE_RECORDER_MICROSOFT_CLIENT_ID
      )?.trim() || '';
  const registration = client.trim() || preset;
  const label = (id: Provider) => t('delivery.' + id);
  const [pair, setPair] = useState<Pair>();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState(false);
  const [setup, setSetup] = useState(false);
  const [requested, setRequested] = useState(false);

  useEffect(() => {
    if (!isTauri()) return;
    let ended = false;
    let timer: ReturnType<typeof setTimeout>;
    async function refresh() {
      try {
        const current = await send(code ? 'poll' : 'status', code);
        if (ended) return;
        setStatus(current);
        if (current.connected && code) {
          setCode('');
          setSetup(false);
          return;
        }
        timer = setTimeout(refresh, code ? 2500 : 15000);
      } catch {
        if (!ended) {
          setError(true);
          setCode('');
        }
      }
    }
    void refresh();
    return () => {
      ended = true;
      clearTimeout(timer);
      if (code) void send('cancel', code).catch(() => {});
    };
  }, [code]);

  useEffect(() => {
    if (!pair) return;
    const timer = setTimeout(() => setPair(undefined), 120000);
    return () => clearTimeout(timer);
  }, [pair]);

  async function act(action: string) {
    setError(false);
    setRequested(false);
    setBusy(true);
    try {
      if (action === 'begin') {
        const input = dav
          ? { provider, client: registration, user: user.trim(), password }
          : { provider, client: registration };
        setPassword('');
        const result = await send<Status | { id: string; url: string }>(
          action,
          JSON.stringify(input)
        );
        if ('url' in result) {
          try {
            await open(result.url);
          } catch (e) {
            await send('cancel', result.id);
            throw e;
          }
          setCode(result.id);
        } else {
          setStatus(result);
          setSetup(false);
        }
      } else if (action === 'pair') {
        setPair(await send<Pair>(action));
      } else {
        setPair(undefined);
        setStatus(await send(action, code));
        setCode('');
        setRequested(action === 'sync');
      }
    } catch {
      setError(true);
    } finally {
      setBusy(false);
    }
  }

  return (
    <Card aria-labelledby="recorder-heading">
      <CardHeader
        titleId="recorder-heading"
        level={2}
        title={
          <span className="inline-flex items-center gap-2">
            <Smartphone size={16} aria-hidden="true" />
            {t('delivery.title')}
          </span>
        }
        description={t('delivery.description')}
        actions={
          <Badge tone={status.connected ? 'success' : 'neutral'} dot>
            {status.connected ? label(status.provider ?? 'onedrive') : t('delivery.off')}
          </Badge>
        }
      />
      <CardBody className="space-y-3 text-ui text-muted-foreground">
        {setup && !code && !status.connected && (
          <>
            <div className="flex flex-wrap gap-2" role="group" aria-label={t('delivery.storage')}>
              {providers.map((id) => (
                <Button
                  key={id}
                  disabled={busy}
                  aria-pressed={id === provider}
                  variant={id === provider ? 'primary' : 'secondary'}
                  onClick={() => {
                    if (provider === id) return;
                    setProvider(id);
                    setError(false);
                    setClient('');
                    setPassword('');
                    setUser('');
                  }}
                >
                  {label(id)}
                </Button>
              ))}
            </div>
            <p>{t('delivery.' + provider + 'Help')}</p>
            {dav ? (
              <>
                <Field label={t('delivery.url')}>
                  <Input
                    disabled={busy}
                    type="url"
                    value={client}
                    onChange={(e) => setClient(e.target.value)}
                  />
                </Field>
                <Field label={t('delivery.user')}>
                  <Input
                    disabled={busy}
                    autoComplete="off"
                    value={user}
                    onChange={(e) => setUser(e.target.value)}
                  />
                </Field>
                <Field label={t('delivery.password')}>
                  <Input
                    disabled={busy}
                    type="password"
                    autoComplete="new-password"
                    value={password}
                    onChange={(e) => setPassword(e.target.value)}
                  />
                </Field>
              </>
            ) : (
              <details key={provider} open={!preset}>
                <summary>{t(preset ? 'delivery.override' : 'delivery.missing')}</summary>
                <Field label={t('delivery.client')} hint={t('delivery.setup')}>
                  <Input
                    disabled={busy}
                    placeholder={preset}
                    value={client}
                    onChange={(e) => setClient(e.target.value)}
                  />
                </Field>
              </details>
            )}
          </>
        )}
        {code && <p role="status">{t('delivery.signIn')}</p>}
        {pair && (
          <div>
            <p>{t('delivery.private')}</p>
            <img
              width="242"
              height="242"
              alt={t('delivery.qr')}
              className="my-3"
              src={'data:image/svg+xml;base64,' + pair.qr}
            />
            <details>
              <summary>{t('delivery.manual')}</summary>
              <code className="select-text break-all">{pair.text}</code>
            </details>
          </div>
        )}
        {error && <Alert tone="error">{t('delivery.failed')}</Alert>}
        {status.failed && <Alert tone="warning">{t('delivery.retry')}</Alert>}
        {requested && <p role="status">{t('delivery.requested')}</p>}
      </CardBody>
      <CardFooter>
        {status.connected ? (
          <>
            <Button disabled={busy} onClick={() => void act('disconnect')}>
              {t('delivery.disconnect')}
            </Button>
            <Button disabled={busy} onClick={() => void act('sync')}>
              {t('delivery.check')}
            </Button>
            <Button
              variant="primary"
              disabled={busy}
              onClick={() => (pair ? setPair(undefined) : void act('pair'))}
            >
              {t(pair ? 'delivery.hide' : 'delivery.pair')}
            </Button>
          </>
        ) : code ? (
          <Button disabled={busy} onClick={() => void act('cancel')}>
            {t('delivery.cancel')}
          </Button>
        ) : setup ? (
          <>
            <Button
              disabled={busy}
              onClick={() => {
                setPassword('');
                setSetup(false);
              }}
            >
              {t('delivery.cancel')}
            </Button>
            <Button
              variant="primary"
              disabled={busy || !registration || (dav && (!user.trim() || !password))}
              onClick={() => void act('begin')}
            >
              {t('delivery.connect', { provider: label(provider) })}
            </Button>
          </>
        ) : (
          <Button onClick={() => setSetup(true)}>{t('delivery.configure')}</Button>
        )}
      </CardFooter>
    </Card>
  );
}
