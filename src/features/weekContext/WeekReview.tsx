import { useId } from 'react';
import { useTranslation } from 'react-i18next';
import { Alert, Badge, Button, Field, Input, Select } from '../../components/ui';
import type { MeetingChoice } from './matching';
import type { Draft, ReviewActivity, ReviewPerson, WeekContextState } from './useWeekContext';

type Group = { key: string; title: string | null; date: string | null; items: ReviewActivity[] };

function groups(activities: ReviewActivity[]): Group[] {
  const out = new Map<string, Group>();
  for (const a of activities) {
    const key = `${a.contextDate ?? ''}\n${a.context ?? ''}`;
    if (!out.has(key)) out.set(key, { key, title: a.context, date: a.contextDate, items: [] });
    out.get(key)!.items.push(a);
  }
  return [...out.values()];
}

const dayLabel = (day: string, locale: string | undefined) =>
  new Date(`${day}T12:00:00`).toLocaleDateString(locale, { day: '2-digit', month: '2-digit' });

/** P4: everything extracted, editable and individually included before anything is saved. */
export function WeekReview({
  state,
  onDiscard,
}: {
  state: WeekContextState;
  onDiscard: () => void;
}) {
  const { t, i18n } = useTranslation();
  const k = (key: string, options?: Record<string, unknown>) => t(`weekContext.${key}`, options);
  const draft = state.draft!;
  const listId = useId();
  const set = (next: (d: Draft) => Draft) => state.setDraft((d) => (d ? next(d) : d));
  const patch = (id: string, values: Partial<ReviewActivity>) =>
    set((d) => ({
      ...d,
      activities: d.activities.map((a) => (a.id === id ? { ...a, ...values } : a)),
    }));
  const patchPerson = (key: string, values: Partial<ReviewPerson>) =>
    set((d) => ({
      ...d,
      people: d.people.map((p) => (p.key === key ? { ...p, ...values } : p)),
    }));
  const includeAll = (ids: Set<string>, include: boolean) =>
    set((d) => ({
      ...d,
      activities: d.activities.map((a) => (ids.has(a.id) ? { ...a, include } : a)),
    }));
  const chosen = draft.activities.filter((a) => a.include).length;
  const newPeople = draft.people.filter((p) => p.include && !p.existing).length;
  const total = chosen + newPeople + 1;
  const names = [...new Set([...state.known, ...draft.people.map((p) => p.existing ?? p.name)])];
  const locale = i18n.resolvedLanguage;
  const saving = state.phase === 'saving';

  return (
    <div className="cx-week-review">
      {state.modelFailed && <Alert tone="warning">{k('model.failed')}</Alert>}
      {state.saveFailed && <Alert tone="error">{k('saveFailed')}</Alert>}

      <section aria-labelledby="week-activities">
        <h2 id="week-activities" className="cx-week-h2">
          {k('review.activities', { count: draft.activities.length })}
        </h2>
        {draft.activities.length === 0 && (
          <p className="cx-week-muted">{k('review.noActivities')}</p>
        )}
        <datalist id={listId}>
          {names.map((name) => (
            <option key={name} value={name} />
          ))}
        </datalist>
        {groups(draft.activities).map((group) => {
          const ids = new Set(group.items.map((a) => a.id));
          const heading = [group.date && dayLabel(group.date, locale), group.title]
            .filter(Boolean)
            .join(' · ');
          return (
            <details key={group.key} open className="cx-week-group">
              <summary>
                <span>{heading || k('review.noContext')}</span>
                <span className="cx-week-muted">
                  {' '}
                  {k('review.groupCount', { count: group.items.length })}
                </span>
              </summary>
              <div className="cx-week-row">
                <Button size="xs" variant="ghost" onClick={() => includeAll(ids, true)}>
                  {k('review.all')}
                </Button>
                <Button size="xs" variant="ghost" onClick={() => includeAll(ids, false)}>
                  {k('review.none')}
                </Button>
              </div>
              <ul className="cx-week-list">
                {group.items.map((a) => (
                  <ActivityRow
                    key={a.id}
                    activity={a}
                    choices={state.choices}
                    list={listId}
                    locale={locale}
                    onChange={(values) => patch(a.id, values)}
                  />
                ))}
              </ul>
            </details>
          );
        })}
      </section>

      <section aria-labelledby="week-people">
        <h2 id="week-people" className="cx-week-h2">
          {k('review.people', { count: draft.people.length })}
        </h2>
        {draft.people.length === 0 && <p className="cx-week-muted">{k('review.noPeople')}</p>}
        <ul className="cx-week-list">
          {draft.people.map((p) => (
            <li key={p.key} className="cx-week-item" data-included={p.include || !!p.existing}>
              {p.existing ? (
                <span className="cx-week-row">
                  <span>{p.existing}</span>
                  <Badge tone="success">{k('review.existing')}</Badge>
                </span>
              ) : (
                <span className="cx-week-row">
                  <input
                    type="checkbox"
                    checked={p.include}
                    aria-label={k('review.includePerson', { name: p.name })}
                    onChange={(e) => patchPerson(p.key, { include: e.target.checked })}
                  />
                  <Input
                    size="sm"
                    value={p.name}
                    maxLength={100}
                    aria-label={k('review.personName')}
                    onChange={(e) => patchPerson(p.key, { name: e.target.value })}
                  />
                </span>
              )}
            </li>
          ))}
        </ul>
      </section>

      <section aria-labelledby="week-note">
        <h2 id="week-note" className="cx-week-h2">
          {k('review.note')}
        </h2>
        <Field label={k('review.noteTitle')}>
          <Input
            value={draft.weekTitle}
            maxLength={200}
            onChange={(e) => set((d) => ({ ...d, weekTitle: e.target.value }))}
          />
        </Field>
        <label className="cx-week-check">
          <input
            type="checkbox"
            checked={draft.keepOriginal}
            onChange={(e) => set((d) => ({ ...d, keepOriginal: e.target.checked }))}
          />
          <span>{k('review.keepOriginal')}</span>
        </label>
      </section>

      <div className="cx-week-actions">
        <Button variant="ghost" disabled={saving} onClick={onDiscard}>
          {k('discard')}
        </Button>
        <Button disabled={saving} onClick={() => state.setPhase('input')}>
          {k('back')}
        </Button>
        <Button variant="primary" disabled={saving} onClick={() => void state.save()}>
          {saving ? k('saving') : k('save', { count: total })}
        </Button>
      </div>
    </div>
  );
}

function ActivityRow({
  activity: a,
  choices,
  list,
  locale,
  onChange,
}: {
  activity: ReviewActivity;
  choices: MeetingChoice[];
  list: string;
  locale: string | undefined;
  onChange: (values: Partial<ReviewActivity>) => void;
}) {
  const { t } = useTranslation();
  const k = (key: string, options?: Record<string, unknown>) => t(`weekContext.${key}`, options);
  return (
    <li className="cx-week-item" data-included={a.include}>
      <div className="cx-week-row">
        <input
          type="checkbox"
          checked={a.include}
          aria-label={k('review.include', { title: a.title })}
          onChange={(e) => onChange({ include: e.target.checked })}
        />
        <Input
          size="sm"
          className="cx-week-title"
          value={a.title}
          maxLength={300}
          aria-label={k('review.title')}
          onChange={(e) => onChange({ title: e.target.value })}
        />
        {a.origin === 'model' && <Badge>{k('review.fromModel')}</Badge>}
      </div>
      <div className="cx-week-row cx-week-fields">
        <Input
          size="sm"
          list={list}
          value={a.owner}
          maxLength={200}
          placeholder={k('review.ownerPlaceholder')}
          aria-label={k('review.owner')}
          onChange={(e) => onChange({ owner: e.target.value })}
        />
        <Input
          size="sm"
          type="date"
          value={a.due ?? ''}
          aria-label={k('review.due')}
          onChange={(e) => onChange({ due: e.target.value || null })}
        />
        <Select
          size="sm"
          value={a.meeting ?? ''}
          aria-label={k('review.meeting')}
          onChange={(e) => onChange({ meeting: e.target.value || null })}
        >
          <option value="">{k('review.noMeeting')}</option>
          {choices.map((c) => (
            <option key={c.key} value={c.key}>
              {`${dayLabel(c.day, locale)} · ${c.title}`}
            </option>
          ))}
        </Select>
      </div>
      {a.source && <p className="cx-week-source">{a.source}</p>}
    </li>
  );
}
