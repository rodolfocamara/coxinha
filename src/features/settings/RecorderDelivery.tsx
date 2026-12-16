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

type Status = { connected: boolean; failed: boolean };
type Pair = { qr: string; text: string };
const send = <T = Status,>(action: string, value = '') =>
  invoke<T>('recorder_delivery', { action, value });

export function RecorderDelivery() {
  const { t } = useTranslation();
  const [status, setStatus] = useState<Status>({ connected: false, failed: false });
  const [client, setClient] = useState('');
  const [code, setCode] = useState('');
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
        const current = await send(code ? 'poll' : 'status');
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
        setCode((await send<{ code: string }>(action, client.trim().toLowerCase())).code);
      } else if (action === 'pair') {
        setPair(await send<Pair>(action));
      } else {
        setPair(undefined);
        setStatus(await send(action));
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
            {t(status.connected ? 'delivery.enabled' : 'delivery.off')}
          </Badge>
        }
      />
      <CardBody className="space-y-3 text-ui text-muted-foreground">
        {setup && !code && !status.connected && (
          <>
            <p>{t('delivery.setup')}</p>
            <Field label={t('delivery.client')}>
              <Input disabled={busy} value={client} onChange={(e) => setClient(e.target.value)} />
            </Field>
          </>
        )}
        {code && (
          <div role="status">
            <p>{t('delivery.signIn')}</p>
            <p className="my-3 select-text font-mono text-xl text-foreground">{code}</p>
            <Button
              onClick={() =>
                void open('https://microsoft.com/devicelogin').catch(() => setError(true))
              }
            >
              {t('delivery.open')}
            </Button>
          </div>
        )}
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
            <Button disabled={busy} onClick={() => setSetup(false)}>
              {t('delivery.cancel')}
            </Button>
            <Button
              variant="primary"
              disabled={busy || !client.trim()}
              onClick={() => void act('begin')}
            >
              {t('delivery.connect')}
            </Button>
          </>
        ) : (
          <Button onClick={() => setSetup(true)}>{t('delivery.configure')}</Button>
        )}
      </CardFooter>
    </Card>
  );
}
