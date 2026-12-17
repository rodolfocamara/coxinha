import { useState, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { Check, ListTodo, Mic, Pause, Play, Plug } from 'lucide-react';
import { Button } from '../../components/ui';
import { quickCaptureTitle } from '../../components/Shell/NavRail';
import { defaultChord, formatChord, useSystemChords } from '../../lib/shortcuts';
import { useOutlookConnection } from '../agenda/useOutlookConnection';
import { toggleCapture } from '../capture/captureActions';
import type { Session } from '../sessions/sessions';
import { openWeekContext } from '../weekContext/weekContext';
import { useWelcome } from './useWelcome';
import demoEn from '../../assets/welcome-demo.en.webp';
import demoPt from '../../assets/welcome-demo.pt-BR.webp';
import stillEn from '../../assets/welcome-demo.en.png';
import stillPt from '../../assets/welcome-demo.pt-BR.png';
import './welcome.css';

type Props = {
  /** Null until the meeting list loads. */
  sessions: Session[] | null;
  /** Refreshes Today's agenda after Outlook connects. */
  onOutlookConnected: () => void;
};

/** Spec 0139 P1: what Coxinha is, a short demo and three one-click steps. */
export function WelcomePanel({ sessions, onOutlookConnected }: Props) {
  const { t, i18n } = useTranslation();
  const outlook = useOutlookConnection({ onReset: onOutlookConnected });
  const welcome = useWelcome(sessions, outlook.connected);
  const [paused, setPaused] = useState(false);
  const recordChord = useSystemChords(
    (s) => s.report?.statuses.find((status) => status.action === 'toggle_recording')?.chord
  );
  if (!welcome.visible) return null;

  const pt = i18n.resolvedLanguage?.startsWith('pt');
  const demo = pt ? demoPt : demoEn;
  const still = pt ? stillPt : stillEn;
  const { steps } = welcome;

  return (
    <section className="cx-glass cx-welcome" aria-labelledby="welcome-title">
      <div className="cx-welcome-demo">
        <picture>
          {!paused && <source srcSet={still} media="(prefers-reduced-motion: reduce)" />}
          <img src={paused ? still : demo} alt={t('welcome.demoAlt')} width={960} height={640} />
        </picture>
        <Button
          size="xs"
          variant="ghost"
          className="cx-welcome-pause"
          aria-pressed={paused}
          onClick={() => setPaused((value) => !value)}
          icon={
            paused ? <Play size={12} aria-hidden="true" /> : <Pause size={12} aria-hidden="true" />
          }
        >
          {paused ? t('welcome.play') : t('welcome.pause')}
        </Button>
      </div>
      <div className="cx-welcome-body">
        <h2 id="welcome-title" className="cx-welcome-title">
          {t('welcome.title')}
        </h2>
        <p className="cx-welcome-lede">{t('welcome.lede')}</p>
        <ol className="cx-welcome-steps">
          <Step
            done={steps.week}
            title={t('welcome.week.title')}
            hint={t('welcome.week.hint')}
            action={
              <Button
                size="sm"
                variant={steps.week ? 'ghost' : 'primary'}
                icon={<ListTodo size={14} aria-hidden="true" />}
                onClick={() => {
                  welcome.markWeekOpened();
                  openWeekContext();
                }}
              >
                {steps.week ? t('welcome.week.again') : t('welcome.week.action')}
              </Button>
            }
          />
          <Step
            done={steps.outlook}
            title={t('welcome.outlook.title')}
            hint={outlook.connecting ? t('welcome.outlook.waiting') : t('welcome.outlook.hint')}
            error={outlook.error}
            action={
              !steps.outlook && (
                <Button
                  size="sm"
                  disabled={outlook.busy}
                  icon={<Plug size={14} aria-hidden="true" />}
                  onClick={outlook.connect}
                >
                  {t('welcome.outlook.action')}
                </Button>
              )
            }
          />
          <Step
            done={steps.record}
            title={t('welcome.record.title')}
            hint={t('welcome.record.hint', {
              chord: formatChord(recordChord ?? defaultChord('toggle_recording')),
            })}
            action={
              !steps.record && (
                <Button
                  size="sm"
                  icon={<Mic size={14} aria-hidden="true" />}
                  onClick={() =>
                    void toggleCapture(quickCaptureTitle(t('shell.record.quickTitle')))
                  }
                >
                  {welcome.recording ? t('welcome.record.stop') : t('welcome.record.action')}
                </Button>
              )
            }
          />
        </ol>
        <Button size="xs" variant="ghost" className="cx-welcome-hide" onClick={welcome.hide}>
          {t('welcome.hide')}
        </Button>
      </div>
    </section>
  );
}

type StepProps = {
  done: boolean;
  title: string;
  hint: string;
  error?: string;
  action: ReactNode;
};

function Step({ done, title, hint, error, action }: StepProps) {
  const { t } = useTranslation();
  return (
    <li className="cx-welcome-step" data-done={done || undefined}>
      <span className="cx-welcome-mark" aria-hidden="true">
        {done && <Check size={12} />}
      </span>
      <div className="cx-welcome-step-text">
        <span className="cx-welcome-step-title">
          {title}
          {done && <span className="sr-only"> ({t('welcome.done')})</span>}
        </span>
        <span className="cx-welcome-step-hint">{hint}</span>
        {error && (
          <span role="alert" className="cx-welcome-step-error">
            {error}
          </span>
        )}
      </div>
      {action}
    </li>
  );
}
