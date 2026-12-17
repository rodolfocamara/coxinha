import { useContextActions } from '../../components/ui/ContextMenu';
import { useEffect, useRef, useState, type ReactNode } from 'react';
import { BellOff, Eye, Info, Square } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { Button } from '../../components/ui';
import type { ActiveCall } from '../../lib/bindings';
import { callKey, dismissCall } from '../detection/meetingDetection';
import { recordDetectedCall, useDirectCapture } from '../detection/directCapture';
import { MeetingDetails } from '../detection/MeetingDetails';
import { RecordTarget } from '../detection/RecordTarget';
import { useInvitations } from '../detection/invitations';
import type { CalendarEvent } from '../agenda/calendar';
import { keepAutoRecording } from './autoRecord';
import { live, refreshLiveStatus, useLiveStatus } from './live';
import { stopCapture } from './captureActions';

export function formatElapsed(ms: number) {
  const s = Math.max(0, Math.floor(ms / 1000));
  const h = Math.floor(s / 3600);
  const mm = String(Math.floor((s % 3600) / 60)).padStart(h ? 2 : 1, '0');
  const ss = String(s % 60).padStart(2, '0');
  return h ? `${h}:${mm}:${ss}` : `${mm}:${ss}`;
}

export type Tone = 'idle' | 'live' | 'attention' | 'busy';
export type View = { key: string; tone: Tone; content: ReactNode; actions?: ReactNode };

export function processingPhase(phase: string) {
  return ['validation', 'inference', 'stopping'].includes(phase) ? phase : 'running';
}

/** True for one render after the strip changes state, so the sweep plays once. */
export function useChanged(key: string) {
  const previous = useRef(key);
  const [changed, setChanged] = useState(false);
  useEffect(() => {
    if (previous.current === key) return;
    previous.current = key;
    setChanged(true);
    const timer = setTimeout(() => setChanged(false), 400);
    return () => clearTimeout(timer);
  }, [key]);
  return changed;
}

export function Levels({ mic, output, paused }: { mic: number; output: number; paused: boolean }) {
  const { t } = useTranslation();
  const level = (peak: number) => (paused ? 0.2 : Math.max(0.2, Math.min(1, peak * 3)));
  const bars = [mic, (mic + output) / 2, output];
  return (
    <span className="cx-levels" role="img" aria-label={t('recorder.levels')}>
      {bars.map((peak, i) => (
        <i key={i} style={{ transform: `scaleY(${level(peak)})`, opacity: paused ? 0.5 : 1 }} />
      ))}
    </span>
  );
}

export function DetectedCall({ call }: { call: ActiveCall }) {
  const { t } = useTranslation();
  const { busy, error, attempt } = useDirectCapture();
  const [details, setDetails] = useState(false);
  const [title, setTitle] = useState(() => t('meetingDetection.newTitle', { app: call.app_name }));
  const invitations = useInvitations();
  // undefined follows the likely calendar meeting; null records alone (spec 0113).
  const [choice, setChoice] = useState<CalendarEvent | null>();
  const event = choice === undefined ? invitations.likely : (choice ?? undefined);
  const sameAttempt = attempt?.key === callKey(call);
  const context = useContextActions(() => [
    {
      id: `${callKey(call)}:record`,
      label: t('contextMenu.record'),
      disabled: busy || !invitations.ready || !(event?.title ?? title).trim(),
      run: () => recordDetectedCall(call, event?.title ?? title, event),
    },
    { id: `${callKey(call)}:details`, label: t('recorder.details'), run: () => setDetails(true) },
    {
      id: `${callKey(call)}:ignore`,
      label: t('recorder.ignore'),
      disabled: busy,
      run: () => dismissCall(callKey(call)),
    },
  ]);
  return (
    <div {...context} className="contents">
      <RecordTarget
        events={invitations.events}
        target={event ?? null}
        onTarget={setChoice}
        onRecord={() => void recordDetectedCall(call, event?.title ?? title, event)}
        busy={busy}
        disabled={busy || !invitations.ready || !(event?.title ?? title).trim()}
      />
      <Button
        size="xs"
        variant="ghost"
        aria-expanded={details}
        onClick={() => setDetails(!details)}
        icon={<Info size={14} aria-hidden="true" />}
      >
        {t('recorder.details')}
      </Button>
      <Button
        size="xs"
        variant="ghost"
        disabled={busy}
        onClick={() => dismissCall(callKey(call))}
        icon={<BellOff size={14} aria-hidden="true" />}
      >
        {t('recorder.ignore')}
      </Button>
      {sameAttempt && error && (
        <span role="alert" className="text-live">
          {t(`meetingDetection.${error}`)}
        </span>
      )}
      {details && (
        <div
          data-no-drag=""
          className="cx-glass absolute right-3 top-[calc(var(--shell-strip-height)+6px)] z-40 w-[26.25rem] max-w-[calc(100vw-6rem)] rounded-md p-4 shadow-xl"
        >
          <MeetingDetails
            title={title}
            setTitle={setTitle}
            event={event}
            setEvent={(next) => setChoice(next ?? null)}
            disabled={busy || !!(sameAttempt && attempt.sessionId)}
          />
        </div>
      )}
    </div>
  );
}

export function AutoStopCountdown({ stopAt }: { stopAt: number }) {
  const { t } = useTranslation();
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    const timer = setInterval(() => setNow(Date.now()), 500);
    return () => clearInterval(timer);
  }, []);
  return (
    <span className="cx-strip-muted tabular-nums">
      {t('recorder.autoStopIn', { time: formatElapsed(stopAt - now + 999) })}
    </span>
  );
}

/** Spec 0097: the bound call ended; the backend stops when this reaches zero. */
export function AutoStopNotice({
  app,
  stopAt,
  busy,
}: {
  app: string;
  stopAt: number;
  busy: boolean;
}) {
  const { t } = useTranslation();
  const context = useContextActions(() => [
    {
      id: `${app}:${stopAt}:auto-stop:stop`,
      label: t('recorder.stopNow'),
      disabled: busy,
      run: stopCapture,
    },
    {
      id: `${app}:${stopAt}:auto-stop:keep`,
      label: t('recorder.keepRecording'),
      disabled: busy,
      run: keepAutoRecording,
    },
  ]);
  return (
    <div {...context} className="contents">
      <Button
        size="xs"
        variant="primary"
        icon={<Square size={13} aria-hidden="true" />}
        disabled={busy}
        onClick={() => void stopCapture()}
      >
        {t('recorder.stopNow')}
      </Button>
      <Button size="xs" variant="ghost" onClick={() => void keepAutoRecording()}>
        {t('recorder.keepRecording')}
      </Button>
    </div>
  );
}

/** "Pausar transcrição": independent of the capture (spec 0097 P3). */
export function LiveToggle({ meetingId }: { meetingId: string }) {
  const { t } = useTranslation();
  const state = useLiveStatus((s) => (s.snapshot?.meeting === meetingId ? s.snapshot.state : null));
  const toggle = () => live.pause(state !== 'paused').then(refreshLiveStatus);
  const context = useContextActions(() =>
    ['running', 'paused', 'loading'].includes(state ?? '')
      ? [
          {
            id: `${meetingId}:live`,
            label: t(state === 'paused' ? 'recorder.liveResume' : 'recorder.livePause'),
            disabled: state === 'loading',
            run: toggle,
          },
        ]
      : []
  );
  if (state !== 'running' && state !== 'paused' && state !== 'loading') return null;
  const paused = state === 'paused';
  return (
    <Button
      {...context}
      size="xs"
      variant="ghost"
      onClick={() =>
        void live
          .pause(!paused)
          .then(refreshLiveStatus)
          .catch(() => {})
      }
    >
      {t(paused ? 'recorder.liveResume' : 'recorder.livePause')}
    </Button>
  );
}

export function OpenMeetingButton({ title, onOpen }: { title: string; onOpen: () => void }) {
  const { t } = useTranslation();
  const label = t('recorder.openMeeting');
  return (
    <Button
      size="xs"
      title={label}
      aria-label={`${label}: ${title}`}
      onClick={onOpen}
      icon={<Eye size={14} aria-hidden="true" />}
    >
      <span className="hidden lg:inline">{label}</span>
    </Button>
  );
}
