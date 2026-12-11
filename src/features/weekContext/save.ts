import type { Note } from '../../lib/bindings';
import { fitAreas } from '../board/hierarchy';
import type { Board, BoardItem } from '../board/model';
import { CARD_SIZE, noteItem } from '../workspace/workspaceModel';
import type { MeetingChoice } from './matching';

export type ReviewedActivity = {
  id: string;
  title: string;
  owner: string;
  due: string | null;
  meeting: MeetingChoice | null;
};

export type SavePlan = {
  activities: ReviewedActivity[];
  /** New people only; existing ones are never sent. */
  people: string[];
  weekTitle: string;
  /** Null when the person chose not to keep the original text. */
  original: string | null;
  areaLabel: string;
};

export type Labels = {
  owner: string;
  due: string;
  meeting: string;
  from: (week: string) => string;
  activities: string;
  people: string;
  original: string;
  consent: string;
};

export type SaveDeps = {
  importPeople: (names: string[], consentOrigin: string) => Promise<unknown>;
  newNote: () => Promise<Note>;
  saveNote: (id: string, markdown: string) => Promise<void>;
  loadBoard: () => Promise<Board>;
  updateBoard: (board: Board) => void;
  flushBoard: () => Promise<void>;
  /** The meeting's session id, creating it from the calendar event if needed. */
  ensureSession: (choice: MeetingChoice) => Promise<string>;
  link: (session: string, note: string) => Promise<void>;
};

/** What a failed save already did; passing it back resumes from there. */
export type SaveProgress = {
  people: boolean;
  /** Created notes; `written` holds the ones whose text is saved. */
  notes: Map<string, Note>;
  written: Set<string>;
  board: boolean;
  sessions: Map<string, string>;
  links: Set<string>;
  week: Note | null;
  weekWritten: boolean;
};

export const freshProgress = (): SaveProgress => ({
  people: false,
  notes: new Map(),
  written: new Set(),
  board: false,
  sessions: new Map(),
  links: new Set(),
  week: null,
  weekWritten: false,
});

const oneLine = (text: string) => text.replace(/\s+/g, ' ').trim();

export function activityMarkdown(activity: ReviewedActivity, weekTitle: string, l: Labels) {
  const facts = [
    activity.owner.trim() && `- ${l.owner}: ${oneLine(activity.owner)}`,
    activity.due && `- ${l.due}: ${activity.due}`,
    activity.meeting &&
      `- ${l.meeting}: ${oneLine(activity.meeting.title)} (${activity.meeting.day})`,
  ].filter(Boolean);
  return [
    `# ${oneLine(activity.title)}`,
    '',
    ...(facts.length ? [...facts, ''] : []),
    l.from(weekTitle),
    '',
  ].join('\n');
}

export function weekMarkdown(plan: SavePlan, l: Labels) {
  const line = (a: ReviewedActivity) =>
    `- ${oneLine(a.title)}${[a.owner.trim(), a.due].filter(Boolean).length ? ` (${[oneLine(a.owner), a.due].filter(Boolean).join(', ')})` : ''}`;
  const parts = [`# ${oneLine(plan.weekTitle)}`, ''];
  if (plan.activities.length)
    parts.push(`## ${l.activities}`, '', ...plan.activities.map(line), '');
  if (plan.people.length) parts.push(`## ${l.people}`, '', ...plan.people.map((p) => `- ${p}`), '');
  if (plan.original?.trim()) parts.push(`## ${l.original}`, '', plan.original.trim(), '');
  return parts.join('\n');
}

const COLUMNS = 3;
const PAD = 16;
const HEADER = 52;
const GAP = 16;

/** A new area right of everything on the board, with one card per note. */
export function placeWeekArea(board: Board, notes: Note[], label: string): Board {
  const existing = board.items;
  const x = existing.length ? Math.max(...existing.map((i) => i.x + i.width)) + 80 : 0;
  const y = existing.length ? Math.min(...existing.map((i) => i.y)) : 0;
  const rows = Math.max(1, Math.ceil(notes.length / COLUMNS));
  const area: BoardItem = {
    id: crypto.randomUUID(),
    kind: 'area',
    x,
    y,
    width: PAD * 2 + COLUMNS * CARD_SIZE.width + (COLUMNS - 1) * GAP,
    height: HEADER + rows * (CARD_SIZE.height + GAP) - GAP + PAD,
    color: 'orange',
    label: label.slice(0, 1000),
    noteId: null,
    notePath: null,
  };
  const cards = notes.map((note, index) =>
    noteItem(
      crypto.randomUUID(),
      note,
      {
        x: x + PAD + (index % COLUMNS) * (CARD_SIZE.width + GAP),
        y: y + HEADER + Math.floor(index / COLUMNS) * (CARD_SIZE.height + GAP),
      },
      'card',
      area.id
    )
  );
  return fitAreas({ ...board, items: [area, ...board.items, ...cards] });
}

/**
 * Spec 0138 P6, in order: people, activity notes, the board area, meeting
 * links, the week note. Each finished step is recorded in `progress`.
 */
export async function saveWeek(
  plan: SavePlan,
  deps: SaveDeps,
  labels: Labels,
  progress: SaveProgress
): Promise<SaveProgress> {
  if (!progress.people && plan.people.length) {
    await deps.importPeople(plan.people, labels.consent);
  }
  progress.people = true;
  for (const activity of plan.activities) {
    if (progress.written.has(activity.id)) continue;
    let note = progress.notes.get(activity.id);
    if (!note) {
      note = await deps.newNote();
      progress.notes.set(activity.id, note);
    }
    await deps.saveNote(note.id, activityMarkdown(activity, plan.weekTitle, labels));
    progress.written.add(activity.id);
  }
  if (!progress.board && plan.activities.length) {
    const board = await deps.loadBoard();
    const notes = plan.activities.map((a) => progress.notes.get(a.id)!);
    deps.updateBoard(placeWeekArea(board, notes, plan.areaLabel));
    await deps.flushBoard();
  }
  progress.board = true;
  for (const activity of plan.activities) {
    const choice = activity.meeting;
    if (!choice || progress.links.has(activity.id)) continue;
    let session = progress.sessions.get(choice.key);
    if (!session) {
      session = await deps.ensureSession(choice);
      progress.sessions.set(choice.key, session);
    }
    await deps.link(session, progress.notes.get(activity.id)!.id);
    progress.links.add(activity.id);
  }
  if (!progress.weekWritten) {
    progress.week ??= await deps.newNote();
    await deps.saveNote(progress.week.id, weekMarkdown(plan, labels));
    progress.weekWritten = true;
  }
  return progress;
}
