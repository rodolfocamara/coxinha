import { useRef, useState, type DragEvent } from 'react';
import { useTranslation } from 'react-i18next';
import { Paperclip, Sparkles } from 'lucide-react';
import { Alert, Button, Field, Textarea } from '../../components/ui';
import { ACCEPTED, acceptsFile } from './weekContext';
import type { WeekContextState } from './useWeekContext';

/** P2: typed or pasted text, plus `.md`/`.txt` files appended under their names. */
export function WeekInput({ state, onSkip }: { state: WeekContextState; onSkip: () => void }) {
  const { t } = useTranslation();
  const k = (key: string, options?: Record<string, unknown>) => t(`weekContext.${key}`, options);
  const picker = useRef<HTMLInputElement>(null);
  const [refused, setRefused] = useState<string[]>([]);

  async function attach(files: File[]) {
    const bad: string[] = [];
    const parts: string[] = [];
    for (const file of files) {
      const verdict = acceptsFile(file);
      if (verdict !== 'ok') {
        bad.push(k(`file.${verdict}`, { name: file.name }));
        continue;
      }
      parts.push(`${k('file.heading', { name: file.name })}\n\n${(await file.text()).trim()}`);
    }
    setRefused(bad);
    if (parts.length)
      state.setText((current) => [current.trim(), ...parts].filter(Boolean).join('\n\n'));
  }

  const onDrop = (event: DragEvent) => {
    event.preventDefault();
    void attach([...event.dataTransfer.files]);
  };
  const empty = !state.text.trim();

  return (
    <div className="cx-week-input" onDragOver={(e) => e.preventDefault()} onDrop={onDrop}>
      <Field label={k('text.label')} hint={k('text.hint')}>
        <Textarea
          rows={14}
          value={state.text}
          onChange={(e) => state.setText(e.target.value)}
          placeholder={k('text.placeholder')}
          className="cx-week-text"
        />
      </Field>
      <div className="cx-week-row">
        <Button
          size="sm"
          icon={<Paperclip size={14} aria-hidden="true" />}
          onClick={() => picker.current?.click()}
        >
          {k('file.attach')}
        </Button>
        <span className="cx-week-muted">{k('file.formats', { formats: ACCEPTED.join(', ') })}</span>
        <input
          ref={picker}
          type="file"
          multiple
          hidden
          accept={ACCEPTED.join(',')}
          data-testid="week-file-input"
          onChange={(e) => {
            void attach([...(e.target.files ?? [])]);
            e.target.value = '';
          }}
        />
      </div>
      {refused.length > 0 && (
        <Alert tone="warning">
          <ul className="cx-week-refused">
            {refused.map((line) => (
              <li key={line}>{line}</li>
            ))}
          </ul>
        </Alert>
      )}
      {state.modelTarget && (
        <label className="cx-week-check">
          <input
            type="checkbox"
            checked={state.useModel}
            onChange={(e) => state.setUseModel(e.target.checked)}
          />
          <span>
            {k('model.use', { target: state.modelTarget })}
            <span className="cx-week-muted"> {k('model.privacy')}</span>
          </span>
        </label>
      )}
      <div className="cx-week-actions">
        <Button variant="ghost" onClick={onSkip}>
          {k('skip')}
        </Button>
        <Button
          variant="primary"
          disabled={empty || state.extracting}
          icon={<Sparkles size={14} aria-hidden="true" />}
          onClick={() => void state.organize()}
        >
          {state.extracting ? k('organizing') : k('organize')}
        </Button>
      </div>
    </div>
  );
}
