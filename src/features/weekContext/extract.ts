import { nameKey } from '../meetings/personChoices';
import { findDate } from './dates';

export type DraftActivity = {
  id: string;
  title: string;
  /** As written: one name, several, or empty. */
  owner: string;
  /** `YYYY-MM-DD` or null. */
  due: string | null;
  /** The heading the item sat under, without its date. */
  context: string | null;
  contextDate: string | null;
  /** The surrounding line, when the title is only part of it. */
  source: string;
  origin: 'local' | 'model';
};

export type Extraction = { activities: DraftActivity[]; people: string[] };

const TASK_HEADING =
  /\b(pendencias?|tarefas?|acoes|a fazer|proximos passos|encaminhamentos|to-?dos?|action items?|next steps|follow-?ups?|open items)\b/;
const PARTICIPANTS =
  /^\**\s*(participantes|participants|presentes|attendees|com)\s*\**\s*:\s*\**\s*(.+)$/i;
const COMMITMENT =
  /\b(vou|vamos|preciso|precisamos|precisa|tenho que|temos que|tem que|ficou de|ficaram de|vai (mandar|enviar|fazer|ver|passar|marcar|revisar|checar|conferir|falar|ligar)|lembrar de|cobrar|pendente|todo|i will|i'll|we will|we'll|need to|needs to|have to|has to|follow up|action item)\b/;
const OWNER_HEADER = /^(quem|dono|donos|responsavel|responsaveis|owner|owners|who|assignee)$/;
const TASK_HEADER =
  /^(o que|o que fazer|tarefa|tarefas|acao|acoes|atividade|pendencia|pendencias|item|what|task|action|to-?do)$/;
const STRONG_TASK_HEADER =
  /^(tarefa|tarefas|acao|acoes|atividade|pendencia|pendencias|task|action|to-?do)$/;
const DUE_HEADER = /^(prazo|quando|data|due|deadline|when|ate quando)$/;
const NOT_PEOPLE = new Set([
  'todos',
  'todas',
  'eu',
  'me',
  'mim',
  'nos',
  'time',
  'equipe',
  'ninguem',
  'everyone',
  'all',
  'team',
  'i',
  'a definir',
  'tbd',
  'sem dono',
]);

const plain = (text: string) =>
  nameKey(text)
    .replace(/[*_`?:]/g, '')
    .trim();

/** Markdown marks, links and trailing punctuation out; first letter up. */
export function cleanTitle(text: string): string {
  const out = text
    .replace(/\[([^\]]*)\]\([^)]*\)/g, '$1')
    .replace(/\*\*|__|`/g, '')
    .replace(/\s+/g, ' ')
    .trim()
    .replace(/^[-–—:;,.\s]+|[\s;,]+$/g, '')
    .slice(0, 300);
  return out.charAt(0).toLocaleUpperCase() + out.slice(1);
}

/** A cell or list of owners as separate names, without notes in parentheses. */
export function splitNames(text: string): string[] {
  return text
    .replace(/\([^)]*\)/g, '')
    .replace(/\*\*|__|`/g, '')
    .split(/\s*(?:,|;|\/|&|\+|\be\b|\band\b)\s*/)
    .map((name) => name.trim().replace(/[.:]+$/, ''))
    .filter(
      (name) =>
        /^\p{Lu}/u.test(name) &&
        name.split(/\s+/).length <= 4 &&
        name.length <= 60 &&
        !NOT_PEOPLE.has(plain(name))
    );
}

/** `### 04/12 14:00 · Data review (\`id\`) · high confidence`: its title and date. */
function readHeading(text: string, today: Date) {
  const date = /^\s*(\d{4}-\d{2}-\d{2}|\d{1,2}\/\d{1,2}(?:\/\d{2,4})?)/.exec(text);
  const rest = (date ? text.slice(date[0].length) : text)
    .replace(/^\s*(\d{1,2}[:h]\d{2}|\d{1,2}h)\s*/, '')
    .replace(/^[\s·|—–-]+/, '');
  const title = cleanTitle(
    rest
      .split(/\s+·\s+|\s+\|\s+/)[0]
      .replace(/\(\s*`[^`]*`[^)]*\)/g, '')
      .replace(/`[^`]*`/g, '')
  );
  return {
    title: title || null,
    date: date ? findDate(date[1], today) : null,
    tasks: TASK_HEADING.test(plain(text)),
  };
}

const cells = (line: string) =>
  line
    .trim()
    .replace(/^\||\|$/g, '')
    .split('|')
    .map((cell) => cell.trim());

const isSeparator = (line: string) =>
  /^\|?\s*:?-{2,}:?\s*(\|\s*:?-{2,}:?\s*)*\|?$/.test(line.trim());

type Table = { owner: number; task: number; due: number };

function tableColumns(header: string[]): Table | null {
  const names = header.map(plain);
  const owner = names.findIndex((n) => OWNER_HEADER.test(n));
  const due = names.findIndex((n) => DUE_HEADER.test(n));
  let task = names.findIndex((n) => TASK_HEADER.test(n));
  const strong = task >= 0 && STRONG_TASK_HEADER.test(names[task]);
  // "O que" alone also heads plain reference tables; an owner or due column says tasks.
  if (task < 0 && owner >= 0) task = names.findIndex((_, i) => i !== owner && i !== due);
  if (task < 0 || (!strong && owner < 0 && due < 0)) return null;
  return { owner, task, due };
}

const BULLET = /^\s*(?:[-*+]|\d+[.)])\s+(.*)$/;
const CHECKBOX = /^\s*[-*+]\s+\[([ xX])\]\s+(.*)$/;
const LABEL =
  /^\**\s*(abertos?|abertas?|pendentes?|pend[e\u00ea]ncias?|todo|to-do|a[c\u00e7][a\u00e3]o|action|follow-?up)\s*\**\s*:\s*\**\s*/i;
const NAMED = /^\**\s*([^:*]{2,60}?)\s*\**\s*:\s*\**\s*(.+)$/;

/**
 * Activities and people in free text or Markdown notes (spec 0138 P3).
 * `known` are people the app already has; they also mark `Name:` bullets.
 */
export function extract(text: string, today: Date, known: string[] = []): Extraction {
  const lines = text.split(/\r?\n/);
  const people = new Map<string, string>();
  const addPerson = (name: string) => {
    if (!people.has(nameKey(name))) people.set(nameKey(name), name);
  };

  // First pass: names from participant lines and owner columns, so that
  // `Name:` bullets anywhere can be recognised.
  for (let i = 0; i < lines.length; i++) {
    const participants = PARTICIPANTS.exec(lines[i].trim());
    if (participants) splitNames(participants[2]).forEach(addPerson);
    if (lines[i].trim().startsWith('|') && isSeparator(lines[i + 1] ?? '')) {
      const columns = tableColumns(cells(lines[i]));
      for (let j = i + 2; columns && columns.owner >= 0 && lines[j]?.trim().startsWith('|'); j++)
        splitNames(cells(lines[j])[columns.owner] ?? '').forEach(addPerson);
    }
  }
  const knownNames = new Set([...known.map(nameKey), ...people.keys()]);
  const isKnown = (names: string) => {
    const split = splitNames(names);
    return split.length > 0 && split.every((n) => knownNames.has(nameKey(n)));
  };

  const activities: DraftActivity[] = [];
  const seen = new Set<string>();
  let heading = { title: null as string | null, date: null as string | null, tasks: false };
  const add = (rawTitle: string, owner: string, due: string | null, source: string) => {
    const title = cleanTitle(rawTitle);
    const key = nameKey(title);
    if (title.length < 3 || seen.has(key)) return;
    seen.add(key);
    activities.push({
      id: `local-${activities.length + 1}`,
      title,
      owner: splitNames(owner).join(', '),
      due,
      context: heading.title,
      contextDate: heading.date,
      source: source.trim().slice(0, 300),
      origin: 'local',
    });
  };

  for (let i = 0; i < lines.length; i++) {
    const line = lines[i];
    const trimmed = line.trim();
    if (!trimmed) continue;
    const h = /^#{1,6}\s+(.*)$/.exec(trimmed);
    if (h) {
      heading = readHeading(h[1], today);
      continue;
    }
    if (PARTICIPANTS.test(trimmed)) continue;
    if (trimmed.startsWith('|') && isSeparator(lines[i + 1] ?? '')) {
      const columns = tableColumns(cells(trimmed));
      let j = i + 2;
      for (; lines[j]?.trim().startsWith('|'); j++) {
        if (!columns) continue;
        const row = cells(lines[j]);
        const task = row[columns.task] ?? '';
        const dueCell = columns.due >= 0 ? (row[columns.due] ?? '') : '';
        const due = findDate(dueCell, today, true) ?? findDate(task, today);
        add(task, columns.owner >= 0 ? (row[columns.owner] ?? '') : '', due, '');
      }
      i = j - 1;
      continue;
    }
    // A bold or colon-ended line that names tasks starts a task list.
    if (/^\**[^|]{2,40}:?\**:?$/.test(trimmed) && TASK_HEADING.test(plain(trimmed))) {
      heading = { ...heading, tasks: true };
      continue;
    }
    const checkbox = CHECKBOX.exec(line);
    if (checkbox) {
      if (checkbox[1] === ' ') bullet(checkbox[2], true);
      continue;
    }
    const item = BULLET.exec(line);
    if (item) {
      // Under a dated heading (a meeting) bullets are usually its open items.
      bullet(item[1], heading.tasks || heading.date !== null);
      continue;
    }
    for (const sentence of trimmed.split(/(?<=[.!?])\s+/)) {
      if (COMMITMENT.test(plain(sentence))) {
        const owner = known
          .concat([...people.values()])
          .find((name) => nameKey(sentence).startsWith(nameKey(name) + ' '));
        // The whole line only when the sentence is part of a longer one.
        add(sentence, owner ?? '', findDate(sentence, today), sentence === trimmed ? '' : trimmed);
      }
    }
  }

  function bullet(content: string, task: boolean) {
    const named = NAMED.exec(content);
    if (named && isKnown(named[1])) {
      add(named[2], named[1], findDate(named[2], today), '');
      return;
    }
    if (task || COMMITMENT.test(plain(content)))
      add(content.replace(LABEL, ''), '', findDate(content, today), '');
  }

  for (const activity of activities) splitNames(activity.owner).forEach(addPerson);
  return { activities, people: [...people.values()] };
}

/** Adds the model's proposals that the local pass did not already find. */
export function merge(
  local: Extraction,
  model: {
    activities: {
      title: string;
      owner: string | null;
      due: string | null;
      context: string | null;
    }[];
    people: string[];
  }
): Extraction {
  const titles = new Set(local.activities.map((a) => nameKey(a.title)));
  const activities = [...local.activities];
  for (const [index, proposal] of model.activities.entries()) {
    const title = cleanTitle(proposal.title);
    if (!title || titles.has(nameKey(title))) continue;
    titles.add(nameKey(title));
    activities.push({
      id: `model-${index + 1}`,
      title,
      owner: proposal.owner ?? '',
      due: proposal.due,
      context: proposal.context,
      contextDate: null,
      source: '',
      origin: 'model',
    });
  }
  const names = new Map(local.people.map((name) => [nameKey(name), name]));
  for (const name of [...model.people, ...activities.flatMap((a) => splitNames(a.owner))])
    if (!names.has(nameKey(name)) && splitNames(name).length === 1) names.set(nameKey(name), name);
  return { activities, people: [...names.values()] };
}
