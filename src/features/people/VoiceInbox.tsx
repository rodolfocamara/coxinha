import { useEffect, useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Alert, Button, EmptyState } from '../../components/ui';
import {
  library,
  type ParticipantCandidate,
  type UnnamedVoice,
  type VoiceInboxData,
} from '../meetings/library';
import { useSessions } from '../sessions/sessions';
import { useSamplePlayer } from './useSamplePlayer';
import { VoiceInboxRow, voiceId } from './VoiceInboxRow';

/** Spec 0149: every unnamed voice that can still be heard, in one list. */
export function VoiceInbox({
  data,
  failed,
  reload,
  disabled,
  act,
}: {
  data: VoiceInboxData;
  failed: boolean;
  reload: () => Promise<void>;
  disabled: boolean;
  act: (action: () => Promise<unknown>) => Promise<void>;
}) {
  const { t } = useTranslation();
  const k = (key: string, options?: Record<string, unknown>) => t(`voiceInbox.${key}`, options);
  const player = useSamplePlayer();
  const sessions = useSessions();
  const titles = useMemo(
    () => new Map((sessions.data ?? []).map((s) => [s.meeting_id, s.title])),
    [sessions.data]
  );
  const [invitees, setInvitees] = useState(() => new Map<string, ParticipantCandidate[]>());
  const meetings = [...new Set(data.groups.flat().map((v) => v.meetingId))].sort().join(' ');
  useEffect(() => {
    let live = true;
    const ids = meetings ? meetings.split(' ') : [];
    // Without them the known people and a new name are still offered.
    void Promise.all(
      ids.map(async (id) => [id, await library.participantContext(id).catch(() => [])] as const)
    ).then((rows) => live && setInvitees(new Map(rows)));
    return () => {
      live = false;
    };
  }, [meetings]);

  /** A failure halfway leaves some voices named, so the list always reloads. */
  async function run(action: () => Promise<unknown>) {
    try {
      await act(action);
    } finally {
      await reload();
    }
  }
  const title = (voice: UnnamedVoice) => titles.get(voice.meetingId) ?? voice.title;

  return (
    <section className="min-w-0 flex-1 overflow-auto p-6" aria-labelledby="voice-inbox-heading">
      <div className="mx-auto max-w-3xl space-y-4">
        <header className="space-y-1">
          <h2 id="voice-inbox-heading" className="text-base font-semibold">
            {k('title')}
          </h2>
          <p className="text-ui text-muted-foreground">{k('intro')}</p>
        </header>
        {failed && (
          <Alert
            tone="error"
            action={
              <Button size="sm" onClick={() => void reload()}>
                {k('retry')}
              </Button>
            }
          >
            {k('failed')}
          </Alert>
        )}
        {data.skipped > 0 && <Alert tone="warning">{k('skipped', { count: data.skipped })}</Alert>}
        {data.groups.length === 0 ? (
          <EmptyState title={k('empty')} />
        ) : (
          <ul className="divide-y divide-border rounded-lg border border-border bg-card">
            {data.groups.map((voices) => (
              <VoiceInboxRow
                key={voiceId(voices[0])}
                voices={voices}
                title={title}
                people={data.people}
                invitees={invitees}
                player={player}
                disabled={disabled}
                run={run}
              />
            ))}
          </ul>
        )}
      </div>
    </section>
  );
}
