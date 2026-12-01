import { useEffect, useState } from 'react';
import { Clock, Trash2 } from 'lucide-react';
import { invoke } from '@tauri-apps/api/core';
import { useTranslation } from 'react-i18next';
import { Alert, Input } from '../../components/ui';
import { SettingsRow, Switch } from './controls';

export type AudioRetentionSettings = { enabled: boolean; days: number };
export const MIN_DAYS = 7;
export const MAX_DAYS = 365;

const load = () => invoke<AudioRetentionSettings>('audio_retention_settings');
const save = (settings: AudioRetentionSettings) =>
  invoke<AudioRetentionSettings>('set_audio_retention_settings', { settings });

/** Spec 0136: automatic removal of processed meeting audio, and after how many days. */
export function AudioRetentionRows() {
  const { t } = useTranslation();
  const [settings, setSettings] = useState<AudioRetentionSettings | null>(null);
  const [days, setDays] = useState(String(MIN_DAYS));
  const [loadError, setLoadError] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    load()
      .then((s) => {
        setSettings(s);
        setDays(String(s.days));
      })
      .catch((e) => setLoadError(String(e)));
  }, []);
  const apply = async (next: AudioRetentionSettings) => {
    setError(null);
    try {
      const saved = await save(next);
      setSettings(saved);
      setDays(String(saved.days));
    } catch (e) {
      setError(String(e));
    }
  };
  return (
    <>
      <SettingsRow
        name="audio-retention"
        icon={Trash2}
        title={t('settings.audioRetention.title')}
        description={t('settings.audioRetention.hint')}
        control={
          <Switch
            name="audio-retention"
            checked={settings?.enabled ?? false}
            disabled={!settings}
            onChange={(enabled) => settings && apply({ ...settings, enabled })}
          />
        }
        below={
          error ? (
            <Alert tone="error">{t('settings.audioRetention.error', { error })}</Alert>
          ) : loadError ? (
            <p className="text-xs text-muted-foreground">
              {t('settings.audioRetention.loadError', { error: loadError })}
            </p>
          ) : null
        }
      />
      <SettingsRow
        name="audio-retention-days"
        icon={Clock}
        title={t('settings.audioRetention.days')}
        description={t('settings.audioRetention.daysHint', { min: MIN_DAYS, max: MAX_DAYS })}
        control={
          <Input
            type="number"
            min={MIN_DAYS}
            max={MAX_DAYS}
            inputMode="numeric"
            className="w-20"
            disabled={!settings?.enabled}
            value={days}
            aria-labelledby="audio-retention-days-title"
            aria-describedby="audio-retention-days-desc"
            onChange={(event) => setDays(event.target.value)}
            onBlur={() => {
              if (!settings) return;
              const value = Number.parseInt(days, 10);
              if (!Number.isFinite(value) || value === settings.days) {
                setDays(String(settings.days));
                return;
              }
              void apply({ ...settings, days: value });
            }}
          />
        }
      />
    </>
  );
}
