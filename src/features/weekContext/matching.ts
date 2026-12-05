import type { CalendarEvent } from '../agenda/calendar';
import { nameKey } from '../meetings/personChoices';
import { matchEvent } from '../meetingsHub/meetingRows';
import type { Session } from '../sessions/sessions';
import { isoDay } from './dates';
import type { DraftActivity } from './extract';

/** A meeting an activity can be linked to: a session, an event, or both. */
export type MeetingChoice = {
  key: string;
  title: string;
  /** Local `YYYY-MM-DD`. */
  day: string;
  session: Session | null;
  event: CalendarEvent | null;
};

const dayOf = (value: string | null) => (value ? isoDay(new Date(value)) : null);

/** Sessions first, each claiming its calendar event so a meeting appears once. */
export function meetingChoices(sessions: Session[], events: CalendarEvent[]): MeetingChoice[] {
  const claimed = new Set<string>();
  const choices: MeetingChoice[] = [];
  for (const session of sessions) {
    const day = dayOf(session.starts_at ?? session.created_at);
    if (!day || session.status === 'cancelled') continue;
    const event = matchEvent(
      session,
      events.filter((e) => !claimed.has(e.id))
    );
    if (event) claimed.add(event.id);
    choices.push({ key: `session:${session.id}`, title: session.title, day, session, event });
  }
  for (const event of events) {
    if (claimed.has(event.id) || event.cancelled) continue;
    const day = dayOf(event.startsAt);
    if (day)
      choices.push({ key: `event:${event.id}`, title: event.title, day, session: null, event });
  }
  return choices.sort((a, b) => b.day.localeCompare(a.day) || a.title.localeCompare(b.title));
}

const words = (text: string) =>
  new Set(
    nameKey(text)
      .split(/[^\p{L}\p{N}]+/u)
      .filter((w) => w.length >= 3)
  );

/**
 * The meeting of the activity's heading: same day, and one title contains the
 * other or they share at least half of the shorter one's words.
 */
export function matchMeeting(activity: DraftActivity, choices: MeetingChoice[]): string | null {
  if (!activity.contextDate || !activity.context) return null;
  const context = nameKey(activity.context);
  const contextWords = words(activity.context);
  let best: { key: string; score: number } | null = null;
  for (const choice of choices) {
    if (choice.day !== activity.contextDate) continue;
    const title = nameKey(choice.title);
    let score = title && (title.includes(context) || context.includes(title)) ? 1 : 0;
    if (!score) {
      const titleWords = words(choice.title);
      const shared = [...titleWords].filter((w) => contextWords.has(w)).length;
      const smaller = Math.min(titleWords.size, contextWords.size);
      score = smaller ? shared / smaller : 0;
    }
    if (score >= 0.5 && (!best || score > best.score)) best = { key: choice.key, score };
  }
  return best?.key ?? null;
}
