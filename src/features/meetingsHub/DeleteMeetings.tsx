import { useState } from 'react';
import { useNavigate } from '@tanstack/react-router';
import { useQueryClient } from '@tanstack/react-query';
import { invoke } from '@tauri-apps/api/core';
import { Trash2 } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { Alert, Button, Sheet } from '../../components/ui';
import { refreshSessionList, type Session } from '../sessions/sessions';
import { LIBRARY_LIST_KEY } from './useMeetingsData';

export function DeleteMeetings({
  sessions,
  detail = false,
}: {
  sessions: Session[];
  detail?: boolean;
}) {
  const { t } = useTranslation();
  const navigate = useNavigate();
  const client = useQueryClient();
  const [open, setOpen] = useState(false);
  const [selected, setSelected] = useState<string[]>([]);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState(false);
  const k = (key: string) => t('meetingsHub.deletion.' + key);
  const available = (s: Session) =>
    !s.live && !['pending', 'running'].includes(s.processing_state ?? '');
  const chosen = sessions.filter((s) => selected.includes(s.id));
  const confirm = async () => {
    if (!chosen.length || !chosen.every(available) || busy) return;
    setBusy(true);
    setError(false);
    try {
      await invoke('library_delete_local_sessions', { ids: chosen.map((s) => s.id) });
      setOpen(false);
      await Promise.all([
        refreshSessionList(),
        client.invalidateQueries({ queryKey: LIBRARY_LIST_KEY }),
      ]);
      if (detail) await navigate({ to: '/meetings' });
    } catch {
      setError(true);
    } finally {
      setBusy(false);
    }
  };
  return (
    <>
      <Button
        variant="ghost"
        size="sm"
        iconOnly
        icon={<Trash2 size={15} />}
        aria-label={k('title')}
        title={k('title')}
        disabled={!sessions.some(available)}
        onClick={() => {
          setSelected(detail ? sessions.map((s) => s.id) : []);
          setError(false);
          setOpen(true);
        }}
      />
      <Sheet
        open={open}
        onOpenChange={(value) => {
          if (!busy) setOpen(value);
        }}
        title={k('title')}
        closeLabel={t('meetingsHub.close')}
        description={k('description')}
        footer={
          <>
            <Button disabled={busy} onClick={() => setOpen(false)}>
              {k('cancel')}
            </Button>
            <Button
              variant="danger"
              disabled={busy || !chosen.length || !chosen.every(available)}
              onClick={confirm}
            >
              {t('meetingsHub.deletion.confirm', { count: chosen.length })}
            </Button>
          </>
        }
      >
        {sessions.map((s) => (
          <label key={s.id} className="flex items-center gap-3 py-2">
            <input
              type="checkbox"
              checked={selected.includes(s.id)}
              disabled={busy || !available(s)}
              onChange={(e) =>
                setSelected(
                  e.target.checked ? [...selected, s.id] : selected.filter((id) => id !== s.id)
                )
              }
            />
            <span>
              {s.title}{' '}
              <small className="text-muted-foreground">
                {new Date(s.starts_at ?? s.created_at).toLocaleString()}
              </small>
            </span>
          </label>
        ))}
        {error && <Alert tone="error">{k('failed')}</Alert>}
      </Sheet>
    </>
  );
}
