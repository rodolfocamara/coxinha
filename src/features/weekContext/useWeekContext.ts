import { useEffect, useMemo, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { useAppStore } from '../../lib/store';
import { calendar } from '../agenda/calendar';
import { boardSession } from '../board/persistence';
import { links } from '../items/items';
import { library } from '../meetings/library';
import { nameKey } from '../meetings/personChoices';
import { voiceCuration } from '../meetings/voiceCuration';
import { createSessionFromEvent } from '../meetingsHub/useMeetingActions';
import { refreshSessionList, sessions } from '../sessions/sessions';
import { isoDay, weekOf } from './dates';
import { extract, merge, type DraftActivity } from './extract';
import { matchMeeting, meetingChoices, type MeetingChoice } from './matching';
import { freshProgress, saveWeek, type Labels, type SaveProgress } from './save';
import { weekContext } from './weekContext';

export type ReviewActivity = DraftActivity & { include: boolean; meeting: string | null };
export type ReviewPerson = { key: string; name: string; include: boolean; existing: string | null };
export type Draft = {
  activities: ReviewActivity[];
  people: ReviewPerson[];
  weekTitle: string;
  keepOriginal: boolean;
};
export type Phase = 'input' | 'review' | 'saving' | 'done';
export type Saved = { activities: number; people: number; links: number };

/** The existing person a name stands for: same name, or the only one with that first name. */
export function existingPerson(name: string, known: string[]): string | null {
  const key = nameKey(name);
  const exact = known.find((k) => nameKey(k) === key);
  if (exact) return exact;
  if (key.includes(' ')) return null;
  const firsts = known.filter((k) => nameKey(k).split(' ')[0] === key);
  return firsts.length === 1 ? firsts[0] : null;
}

const short = (date: Date, locale: string | undefined) =>
  date.toLocaleDateString(locale, { day: '2-digit', month: '2-digit' });

/** State and actions of the week step (spec 0138). Nothing is written before `save`. */
export function useWeekContext(initialToday?: Date) {
  const [today] = useState(() => initialToday ?? new Date());
  const { t, i18n } = useTranslation();
  const k = (key: string, options?: Record<string, unknown>) => t(`weekContext.${key}`, options);
  const newNote = useAppStore((s) => s.newNote);
  const saveNote = useAppStore((s) => s.saveNote);
  const [text, setText] = useState('');
  const [phase, setPhase] = useState<Phase>('input');
  const [draft, setDraft] = useState<Draft | null>(null);
  const [known, setKnown] = useState<string[]>([]);
  const [choices, setChoices] = useState<MeetingChoice[]>([]);
  const [modelTarget, setModelTarget] = useState<string | null>(null);
  const [useModel, setUseModel] = useState(false);
  const [extracting, setExtracting] = useState(false);
  const [modelFailed, setModelFailed] = useState(false);
  const [saveFailed, setSaveFailed] = useState(false);
  const [saved, setSaved] = useState<Saved | null>(null);
  const progress = useRef<SaveProgress>(freshProgress());

  // Extraction waits for these, so an early "Organizar" still sees known people and meetings.
  const context = useRef<Promise<{ known: string[]; choices: MeetingChoice[] }> | null>(null);
  useEffect(() => {
    let live = true;
    weekContext
      .status()
      .then((s) => live && setModelTarget(s.modelTarget))
      .catch(() => undefined);
    context.current = Promise.all([
      voiceCuration
        .profiles()
        .then((p) => p.profiles.map((x) => x.name))
        .catch(() => [] as string[]),
      sessions.list().catch(() => []),
      calendar.status().catch(() => null),
    ]).then(([names, list, snapshot]) => {
      const loaded = { known: names, choices: meetingChoices(list, snapshot?.events ?? []) };
      if (live) {
        setKnown(loaded.known);
        setChoices(loaded.choices);
      }
      return loaded;
    });
    return () => {
      live = false;
    };
  }, []);

  const week = useMemo(() => weekOf(today), [today]);
  const locale = i18n.resolvedLanguage;

  async function organize() {
    setExtracting(true);
    setModelFailed(false);
    try {
      await organizeText();
    } finally {
      setExtracting(false);
    }
  }

  async function organizeText() {
    const { known, choices } = (await context.current) ?? { known: [], choices: [] };
    let found = extract(text, today, known);
    if (useModel && modelTarget) {
      try {
        found = merge(found, await weekContext.modelExtract(text, isoDay(today)));
      } catch {
        setModelFailed(true);
      }
    }
    const people = new Map<string, ReviewPerson>();
    for (const name of found.people) {
      const existing = existingPerson(name, known);
      const key = nameKey(existing ?? name);
      if (!people.has(key)) people.set(key, { key, name, include: !existing, existing });
    }
    setDraft({
      activities: found.activities.map((a) => ({
        ...a,
        include: true,
        meeting: matchMeeting(a, choices),
      })),
      people: [...people.values()],
      weekTitle: k('weekTitle', { start: short(week.start, locale), end: short(week.end, locale) }),
      keepOriginal: true,
    });
    setPhase('review');
  }

  const labels: Labels = {
    owner: k('note.owner'),
    due: k('note.due'),
    meeting: k('note.meeting'),
    from: (title) => k('note.from', { title }),
    activities: k('note.activities'),
    people: k('note.people'),
    original: k('note.original'),
    consent: k('consent'),
  };

  async function save() {
    if (!draft) return;
    setPhase('saving');
    setSaveFailed(false);
    const chosen = draft.activities.filter((a) => a.include && a.title.trim());
    const byKey = new Map(choices.map((c) => [c.key, c]));
    try {
      await saveWeek(
        {
          activities: chosen.map((a) => ({
            id: a.id,
            title: a.title,
            owner: a.owner,
            due: a.due,
            meeting: (a.meeting && byKey.get(a.meeting)) || null,
          })),
          people: draft.people
            .filter((p) => p.include && !p.existing && p.name.trim())
            .map((p) => p.name.trim()),
          weekTitle:
            draft.weekTitle.trim() ||
            k('weekTitle', { start: short(week.start, locale), end: short(week.end, locale) }),
          original: draft.keepOriginal ? text : null,
          areaLabel: k('areaLabel', { start: short(week.start, locale) }),
        },
        {
          importPeople: (names, origin) => library.importPeople(names, origin),
          newNote,
          saveNote,
          loadBoard: () => boardSession.load(),
          updateBoard: (board) => boardSession.update(board),
          flushBoard: () => boardSession.flush(),
          ensureSession: async (choice) =>
            choice.session?.id ?? (await createSessionFromEvent(choice.event!)).id,
          link: (session, note) => links.add(session, note),
        },
        labels,
        progress.current
      );
      void refreshSessionList();
      setSaved({
        activities: progress.current.written.size,
        people: draft.people.filter((p) => p.include && !p.existing).length,
        links: progress.current.links.size,
      });
      setPhase('done');
    } catch {
      setSaveFailed(true);
      setPhase('review');
    }
  }

  return {
    text,
    setText,
    phase,
    setPhase,
    draft,
    setDraft,
    choices,
    known,
    modelTarget,
    useModel,
    setUseModel,
    extracting,
    modelFailed,
    saveFailed,
    saved,
    organize,
    save,
  };
}

export type WeekContextState = ReturnType<typeof useWeekContext>;
