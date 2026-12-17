import { useState } from 'react';
import { useNavigate } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { Button } from '../../components/ui';
import { formatChord, useSystemChords } from '../../lib/shortcuts';
import { settingsLocation } from '../settings/settingsIndex';

const DISMISSED_KEY = 'shortcuts.notice.dismissed';

function readDismissed() {
  try {
    return localStorage.getItem(DISMISSED_KEY);
  } catch {
    return null;
  }
}

/**
 * A system chord that failed at startup would otherwise fail in silence (spec 0128 P6).
 * Dismiss holds for the same chords across restarts; a new failing chord shows it again (spec 0139 P3).
 */
export function ShortcutNotice() {
  const { t } = useTranslation();
  const navigate = useNavigate();
  const report = useSystemChords((state) => state.report);
  const [dismissed, setDismissed] = useState(readDismissed);
  const broken = report?.statuses.filter((status) => status.failure || status.conflict) ?? [];
  const key = broken
    .map((status) => status.chord)
    .sort()
    .join('|');
  if (broken.length === 0 || dismissed === key) return null;
  const dismiss = () => {
    try {
      localStorage.setItem(DISMISSED_KEY, key);
    } catch {
      // Storage unavailable: hidden for this run only.
    }
    setDismissed(key);
  };
  return (
    <div role="alert" className="flex items-center gap-3 border-b px-4 py-2 text-sm">
      <span className="min-w-0 flex-1">
        {t('shortcuts.notice.message', {
          chords: broken.map((status) => formatChord(status.chord)).join(', '),
        })}
      </span>
      <Button size="sm" onClick={() => void navigate(settingsLocation('shortcuts'))}>
        {t('shortcuts.notice.open')}
      </Button>
      <Button size="sm" variant="ghost" onClick={dismiss}>
        {t('shortcuts.notice.dismiss')}
      </Button>
    </div>
  );
}
