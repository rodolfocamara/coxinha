import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { CalendarCheck } from 'lucide-react';
import { library } from '../meetings/library';
import { refreshSessionList } from '../sessions/sessions';
import { PropAction, PropGroup, PropRow } from './PropertySheet';

/** Spec 0148 P2: the recording was linked without a question; one click undoes it. */
export function AutomaticLink({
  sessionId,
  onUndone,
}: {
  sessionId: string;
  onUndone: () => void;
}) {
  const { t } = useTranslation();
  const k = (key: string) => t(`meetingsHub.automaticLink.${key}`);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState(false);

  async function undo() {
    setBusy(true);
    setError(false);
    try {
      await library.undoAutomaticLink(sessionId);
      await refreshSessionList();
      onUndone();
    } catch {
      setError(true);
    } finally {
      setBusy(false);
    }
  }

  return (
    <PropGroup>
      <PropRow
        icon={CalendarCheck}
        label={t('meetingDetail.rows.calendar')}
        action={
          <PropAction name={k('undoName')} disabled={busy} onClick={() => void undo()}>
            {k('undo')}
          </PropAction>
        }
      >
        {k('linked')}
        {error && (
          <span className="ch-peek-error" role="alert">
            {k('failed')}
          </span>
        )}
      </PropRow>
    </PropGroup>
  );
}
