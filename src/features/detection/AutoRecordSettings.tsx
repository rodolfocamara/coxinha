import { useTranslation } from 'react-i18next';
import { CircleDot, PhoneOff } from 'lucide-react';
import { Alert } from '../../components/ui';
import { updateAutoRecord, useAutoRecord } from '../capture/autoRecord';
import { SettingsRow, Switch } from '../settings/controls';
import { useMeetingDetection } from './meetingDetection';

/** Ajustes > Gravação rows for spec 0097. Hidden until the backend answers. */
export function AutoRecordSettings() {
  const { t } = useTranslation();
  const k = (key: string) => t(`people.settings.autoRecord.${key}`);
  const settings = useAutoRecord((s) => s.status?.settings);
  const detecting = useMeetingDetection((s) => s.enabled);
  const initialized = useMeetingDetection((s) => !!s.status);
  const unsupported = useMeetingDetection((s) => !!s.status && !s.status.supported);
  if (!settings) return null;
  return (
    <>
      <SettingsRow
        name="auto-record"
        icon={CircleDot}
        title={k('title')}
        description={k('hint')}
        control={
          <Switch
            name="auto-record"
            checked={settings.enabled}
            disabled={unsupported || !initialized}
            onChange={(enabled) => void updateAutoRecord({ enabled })}
          />
        }
        below={!detecting && !settings.enabled && <Alert tone="info">{k('needsDetection')}</Alert>}
      />
      {/* Spec 0118: applies to every recording made during a call. */}
      <SettingsRow
        name="auto-stop"
        icon={PhoneOff}
        title={k('stopTitle')}
        description={k('stopHint')}
        control={
          <Switch
            name="auto-stop"
            checked={settings.stopWhenCallEnds}
            onChange={(stopWhenCallEnds) => void updateAutoRecord({ stopWhenCallEnds })}
          />
        }
      />
    </>
  );
}
