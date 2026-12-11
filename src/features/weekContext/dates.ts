/** Local calendar dates as `YYYY-MM-DD`, never through UTC. */
export function isoDay(date: Date): string {
  const pad = (n: number) => String(n).padStart(2, '0');
  return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}`;
}

export function addDays(date: Date, days: number): Date {
  const next = new Date(date.getFullYear(), date.getMonth(), date.getDate());
  next.setDate(next.getDate() + days);
  return next;
}

/** Monday to Sunday around `today` (ISO week). */
export function weekOf(today: Date): { start: Date; end: Date } {
  const offset = (today.getDay() + 6) % 7;
  const start = addDays(today, -offset);
  return { start, end: addDays(start, 6) };
}

const strip = (text: string) => text.normalize('NFKD').replace(/\p{M}/gu, '').toLocaleLowerCase();

// Abbreviations only in a due column: "ter" and "sex" are also plain words.
const WEEKDAYS: [string, string, number][] = [
  ['domingo|sunday', 'dom', 0],
  ['segunda(?:-feira)?|monday', 'seg', 1],
  ['terca(?:-feira)?|tuesday', 'ter', 2],
  ['quarta(?:-feira)?|wednesday', 'qua', 3],
  ['quinta(?:-feira)?|thursday', 'qui', 4],
  ['sexta(?:-feira)?|friday', 'sex', 5],
  ['sabado|saturday', 'sab', 6],
];
// In running text a relative day counts only as a deadline ("by Friday").
const PAST = /\b(desde|since|from|em|on|de|dia|no|na)\s*$/;
const LEAD = '(?:ate|para|pra|by|until|due|prazo:?)\\s+(?:a\\s+|o\\s+|next\\s+)?';

/** The year that puts day/month nearest to `today`. */
function nearest(day: number, month: number, today: Date): Date | null {
  let best: Date | null = null;
  for (const year of [today.getFullYear() - 1, today.getFullYear(), today.getFullYear() + 1]) {
    const candidate = new Date(year, month - 1, day);
    if (candidate.getMonth() !== month - 1) continue;
    if (!best || Math.abs(+candidate - +today) < Math.abs(+best - +today)) best = candidate;
  }
  return best;
}

function valid(year: number, month: number, day: number): Date | null {
  const date = new Date(year, month - 1, day);
  return date.getFullYear() === year && date.getMonth() === month - 1 && date.getDate() === day
    ? date
    : null;
}

/**
 * The first date the text names, resolved against `today`; null when none.
 * `column` is a due-date cell, where any day word is the deadline.
 */
export function findDate(text: string, today: Date, column = false): string | null {
  // In running text a date after "desde", "em" and the like is when something
  // happened, not a deadline.
  const deadline = (match: RegExpExecArray) => {
    const start = match.index + match[0].search(/\d/);
    return column || !PAST.test(strip(text.slice(Math.max(0, start - 12), start)));
  };
  for (const iso of text.matchAll(/\b(\d{4})-(\d{2})-(\d{2})\b/g)) {
    const date = valid(Number(iso[1]), Number(iso[2]), Number(iso[3]));
    if (date && deadline(iso)) return isoDay(date);
  }
  for (const dm of text.matchAll(
    /(?:^|[^\d/])(\d{1,2})\/(\d{1,2})(?:\/(\d{4}|\d{2}))?(?![\d/])/g
  )) {
    if (!deadline(dm)) continue;
    const day = Number(dm[1]);
    const month = Number(dm[2]);
    if (dm[3]) {
      const year = Number(dm[3].length === 2 ? `20${dm[3]}` : dm[3]);
      const date = valid(year, month, day);
      if (date) return isoDay(date);
    } else if (month >= 1 && month <= 12 && day >= 1 && day <= 31) {
      const date = nearest(day, month, today);
      if (date) return isoDay(date);
    }
  }
  const plain = strip(text);
  const lead = column ? '' : LEAD;
  const says = (words: string) => new RegExp(`\\b${lead}(?:${words})\\b`).test(plain);
  if (says('hoje|today')) return isoDay(today);
  if (says('amanha|tomorrow')) return isoDay(addDays(today, 1));
  for (const [words, short, weekday] of WEEKDAYS) {
    if (says(column ? `${words}|${short}` : words))
      return isoDay(addDays(today, (weekday - today.getDay() + 7) % 7));
  }
  return null;
}
