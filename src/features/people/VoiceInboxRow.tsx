import { useId, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Pause, Play } from 'lucide-react';
import { Button } from '../../components/ui';
import { library, type ParticipantCandidate, type UnnamedVoice } from '../meetings/library';
import { PersonCombobox } from '../meetings/PersonCombobox';
import {
  mergeParticipants,
  personChoices,
  resolveTyped,
  type Person,
  type Pick,
} from '../meetings/personChoices';
import type { useSamplePlayer } from './useSamplePlayer';

const SOON_MS = 2 * 24 * 60 * 60 * 1000;
export const voiceId = (v: UnnamedVoice) => `${v.job}:${v.track}:${v.speaker}`;

/** Voices that sound alike: listen, uncheck what is not, name them once. */
export function VoiceInboxRow({
  voices,
  title,
  people,
  invitees,
  player,
  disabled,
  locked,
  run,
}: {
  voices: UnnamedVoice[];
  title: (voice: UnnamedVoice) => string;
  people: Person[];
  invitees: Map<string, ParticipantCandidate[]>;
  player: ReturnType<typeof useSamplePlayer>;
  disabled: boolean;
  /** The list may be stale: a voice in it could have a name already. */
  locked: boolean;
  run: (action: () => Promise<unknown>) => Promise<void>;
}) {
  const { t, i18n } = useTranslation();
  const locale = i18n.resolvedLanguage ?? i18n.language;
  const k = (key: string, options?: Record<string, unknown>) => t(`voiceInbox.${key}`, options);
  const alikeId = useId();
  const [text, setText] = useState('');
  const [picked, setPicked] = useState<Pick | null>(null);
  const [out, setOut] = useState<ReadonlySet<string>>(new Set());
  const several = voices.length > 1;
  // Alone it has no checkbox, so an earlier uncheck no longer applies.
  const checked = several ? voices.filter((v) => !out.has(voiceId(v))) : voices;
  const choices = personChoices(
    people,
    mergeParticipants(...checked.map((v) => invitees.get(v.meetingId) ?? []))
  );
  // A name typed as new may exist by now, after a confirmation that failed halfway.
  const choice = picked?.kind === 'person' ? picked : resolveTyped(choices, text);
  const ready = !disabled && !locked && checked.length > 0;

  const day = (date: Date) =>
    new Intl.DateTimeFormat(locale, { day: 'numeric', month: 'short' }).format(date);
  function recorded(voice: UnnamedVoice) {
    const date = new Date(voice.createdAt.replace(' ', 'T') + 'Z');
    return Number.isNaN(date.getTime())
      ? voice.createdAt
      : new Intl.DateTimeFormat(locale, {
          day: 'numeric',
          month: 'short',
          hour: '2-digit',
          minute: '2-digit',
        }).format(date);
  }
  function facts(voice: UnnamedVoice) {
    const minutes = Math.round(voice.speechMs / 60_000);
    const until = voice.removeAfter == null ? null : new Date(voice.removeAfter * 1000);
    return (
      <>
        {recorded(voice)} · {minutes ? k('speech', { minutes }) : k('speechShort')} ·{' '}
        <span className={until && until.getTime() - Date.now() < SOON_MS ? 'text-warning' : ''}>
          {until ? k('until', { date: day(until) }) : k('kept')}
        </span>
      </>
    );
  }
  function listen(voice: UnnamedVoice) {
    const id = voiceId(voice);
    const on = player.playing === id;
    const label = on ? k('stop') : k('listen', { title: title(voice) });
    return (
      <button
        type="button"
        className="grid size-8 shrink-0 place-items-center rounded-full border border-border hover:bg-accent focus-visible:outline focus-visible:outline-ring"
        aria-pressed={on}
        aria-label={label}
        title={label}
        onClick={() => player.toggle({ ...voice, sampleId: id })}
      >
        {on ? <Pause size={14} aria-hidden="true" /> : <Play size={14} aria-hidden="true" />}
      </button>
    );
  }

  function confirm() {
    if (!ready || !choice) return;
    void run(async () => {
      const id =
        choice.kind === 'person'
          ? choice.id
          : choice.kind === 'invitee'
            ? await library.createPerson(choice.invitee.name.trim(), t('speakers.inviteeConsent'))
            : await library.createPerson(choice.label, k('origin'));
      for (const v of checked)
        await library.confirmSpeaker(v.job, v.speaker, id, k('origin'), v.track);
    }).then(
      () => {
        setText('');
        setPicked(null);
      },
      () => undefined
    );
  }
  function notParticipant() {
    if (!ready) return;
    void run(async () => {
      for (const v of checked)
        await library.rejectSpeaker(
          v.job,
          v.speaker,
          t('speakerNaming.notParticipantOrigin'),
          v.track
        );
    }).catch(() => undefined);
  }

  return (
    <li>
      <fieldset
        disabled={disabled}
        aria-label={k('rowLabel', { title: title(voices[0]) })}
        className="min-w-0 space-y-2.5 px-4 py-3.5"
      >
        {several && (
          <p id={alikeId} className="text-xs text-muted-foreground">
            <span className="font-medium text-foreground">
              {k('recordings', { count: voices.length })}
            </span>
            {' · '}
            {k('alike')}
          </p>
        )}
        <ul className="space-y-1.5" aria-describedby={several ? alikeId : undefined}>
          {voices.map((voice) => {
            const id = voiceId(voice);
            return (
              <li key={id} className="flex items-center gap-3">
                {several && (
                  <input
                    type="checkbox"
                    className="size-4 shrink-0 accent-primary"
                    aria-label={k('include', { title: title(voice) })}
                    checked={!out.has(id)}
                    onChange={() =>
                      setOut((now) => {
                        const next = new Set(now);
                        if (!next.delete(id)) next.add(id);
                        return next;
                      })
                    }
                  />
                )}
                {listen(voice)}
                <div className="min-w-0 flex-1">
                  <p className="truncate text-sm font-medium">{title(voice)}</p>
                  <p className="text-xs text-muted-foreground tabular-nums">{facts(voice)}</p>
                  {player.failed === id && (
                    <p role="alert" className="text-xs text-destructive">
                      {t('people.sample.playError')}
                    </p>
                  )}
                </div>
              </li>
            );
          })}
        </ul>
        <div className="flex flex-wrap items-center gap-2">
          <div className="flex min-w-0 flex-1 basis-56">
            <PersonCombobox
              label={t('speakerNaming.who')}
              choices={choices}
              text={text}
              onText={(value) => {
                setText(value);
                setPicked(null);
              }}
              onPick={(pick) => {
                setPicked(pick);
                setText(pick.label);
              }}
              onSubmit={confirm}
              disabled={disabled}
            />
          </div>
          <Button size="sm" variant="primary" disabled={!ready || !choice} onClick={confirm}>
            {k('confirm')}
          </Button>
          <Button size="sm" variant="ghost" disabled={!ready} onClick={notParticipant}>
            {t('speakerNaming.notParticipant')}
          </Button>
        </div>
        {!!text.trim() && !choice && (
          <p role="status" className="text-xs text-warning">
            {t('speakerNaming.pickHomonym')}
          </p>
        )}
        {choice?.kind === 'new' && (
          <p role="status" className="text-xs text-muted-foreground">
            {t('speakerNaming.newPerson', { name: choice.label })}
          </p>
        )}
      </fieldset>
    </li>
  );
}
