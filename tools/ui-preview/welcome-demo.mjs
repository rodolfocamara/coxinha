#!/usr/bin/env node
/**
 * Records the welcome demo (first run): Today, the week in Meetings, one
 * meeting's summary and transcript, the Workspace board. Fixture data only.
 * Writes an animated WebP and a still poster per language into src/assets.
 *
 *   node tools/ui-preview/welcome-demo.mjs [--locales en,pt-BR] [--keep DIR]
 *
 * Needs ffmpeg and ImageMagick (`magick`).
 */
import { execFileSync } from 'node:child_process';
import { mkdtempSync, readdirSync, rmSync, statSync } from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { FIXED_NOW, devServer, here, initScripts, launch } from './harness.mjs';

const flag = (name, fallback) => {
  const i = process.argv.indexOf(`--${name}`);
  return i < 0 ? fallback : process.argv[i + 1];
};
const locales = flag('locales', 'en,pt-BR').split(',');
const keep = flag('keep', null);
const assets = path.resolve(here, '../../src/assets');
const VIEWPORT = { width: 1200, height: 800 };
const WIDTH = 960;
const FPS = 12;
const MAX_BYTES = 1_200_000;

const SUMMARY = {
  en: `**API v2 contract and the queue alert**

- Rita takes the contract review; security looks at tokens before Friday.
- Security review booked for Thursday morning.
- Tiago sends the draft today.`,
  'pt-BR': `**Contrato da API v2 e alerta da fila**

- Rita fica com a revisão do contrato; segurança olha os tokens antes de sexta.
- Revisão de segurança marcada para quinta de manhã.
- Tiago manda o rascunho hoje.`,
};

/** A drawn pointer: headless video has no OS cursor. */
const POINTER = `(() => {
  const draw = () => {
    if (!document.body || document.getElementById('cx-demo-pointer')) return;
    const p = document.createElement('div');
    p.id = 'cx-demo-pointer';
    p.innerHTML = '<svg width="22" height="22" viewBox="0 0 24 24"><path d="M4 2l15 9-7 1.6L8.6 20z" fill="#fff" stroke="#111" stroke-width="1.4" stroke-linejoin="round"/></svg>';
    Object.assign(p.style, { position: 'fixed', left: '-40px', top: '-40px', zIndex: 2147483647, pointerEvents: 'none', transition: 'transform 120ms ease', filter: 'drop-shadow(0 1px 2px rgba(0,0,0,.6))' });
    document.body.appendChild(p);
    addEventListener('mousemove', (e) => { p.style.left = e.clientX - 3 + 'px'; p.style.top = e.clientY - 2 + 'px'; }, true);
    addEventListener('mousedown', () => (p.style.transform = 'scale(0.82)'), true);
    addEventListener('mouseup', () => (p.style.transform = ''), true);
  };
  addEventListener('DOMContentLoaded', draw);
  setInterval(draw, 300);
})();`;

async function record(browser, url, locale, dir) {
  const context = await browser.newContext({
    viewport: VIEWPORT,
    colorScheme: 'dark',
    locale,
    recordVideo: { dir, size: VIEWPORT },
  });
  const page = await context.newPage();
  const born = Date.now();
  await page.clock.setFixedTime(new Date(FIXED_NOW));
  for (const script of await initScripts({})) await page.addInitScript(script);
  await page.addInitScript(
    ([summary]) => {
      localStorage.setItem('coxinha.themePref', 'dark');
      const f = (window.__cxFixtures = window.__cxFixtures || {});
      f.library_meeting_summary = ({ meetingId }) =>
        meetingId === 'm-rita' ? { markdown: summary, generatedAt: '2026-10-31T19:40:00Z' } : null;
      f.items_list = () => [];
      f.library_speaker_levels = () => null;
      f.library_calendar_matches = () => [];
      f.week_context_status = () => ({ offered: true, modelTarget: null });
    },
    [SUMMARY[locale] ?? SUMMARY.en]
  );
  await page.addInitScript(POINTER);
  await page.goto(url, { waitUntil: 'domcontentloaded' });
  await page.waitForFunction(() => window.__coxinha?.router, null, { timeout: 30000 });
  await page.waitForTimeout(700);
  const start = (Date.now() - born) / 1000;
  await page.mouse.move(600, 400);

  const marks = [];
  const mark = (name) =>
    marks.push([name, Number(((Date.now() - born) / 1000 - start).toFixed(1))]);
  const glide = async (locator, { click = true, pause = 250 } = {}) => {
    const box = await locator.boundingBox();
    if (!box) throw new Error(`not on screen: ${locator}`);
    await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2, { steps: 10 });
    await page.waitForTimeout(pause);
    if (click) await page.mouse.click(box.x + box.width / 2, box.y + box.height / 2);
  };
  const rail = (name) => page.locator('nav.cx-nav').getByRole('button', { name }).first();

  // Today: the agenda and what waits for review.
  mark('today');
  await glide(page.getByText(/Comitê de produto/).first(), { click: false, pause: 900 });

  // Meetings: the week, then last week's 1:1.
  await glide(rail(/^(Meetings|Reuniões)$/));
  mark('meetings week');
  await page.waitForTimeout(900);
  await glide(page.getByRole('button', { name: /previous|anterior/i }).first(), { pause: 150 });
  await page.waitForTimeout(300);
  await glide(
    page
      .locator('.ch-main')
      .getByRole('button', { name: /1:1 com a Rita/ })
      .first()
  );
  mark('meeting peek');
  await page.waitForTimeout(1100);
  await glide(page.locator('.ch-peek').getByRole('button', { name: /Open meeting|Abrir reunião/ }));
  mark('meeting summary');
  await page.waitForTimeout(1400);
  await glide(page.getByRole('tab', { name: /^(Transcript|Transcrição)/ }).first());
  mark('transcript');
  await page.waitForTimeout(1500);

  // Workspace: activities on the board.
  await glide(rail(/^Workspace$/));
  mark('workspace');
  await page.waitForTimeout(700);
  await glide(page.getByText(/Contrato de API v2/).last(), { click: false, pause: 1200 });
  const end = (Date.now() - born) / 1000;

  const video = page.video();
  await context.close();
  return { file: await video.path(), start, end, marks };
}

function encode({ file, start, end, marks }, locale, work) {
  const base = path.join(assets, `welcome-demo.${locale}`);
  const frames = path.join(work, `frames-${locale}`);
  execFileSync('mkdir', ['-p', frames]);
  execFileSync('ffmpeg', [
    '-v',
    'error',
    '-y',
    '-ss',
    String(start),
    '-to',
    String(end),
    '-i',
    file,
    '-vf',
    `fps=${FPS},scale=${WIDTH}:-2:flags=lanczos`,
    path.join(frames, 'f%04d.png'),
  ]);
  const list = readdirSync(frames).sort();
  // The poster is the first frame: Today with the agenda.
  execFileSync('magick', [path.join(frames, list[0]), '-strip', '-colors', '128', `${base}.png`]);
  for (const quality of [80, 70, 60, 50, 42, 35]) {
    execFileSync('ffmpeg', [
      '-v',
      'error',
      '-y',
      '-framerate',
      String(FPS),
      '-i',
      path.join(frames, 'f%04d.png'),
      '-c:v',
      'libwebp_anim',
      '-lossless',
      '0',
      '-q:v',
      String(quality),
      '-compression_level',
      '6',
      '-preset',
      'picture',
      '-loop',
      '0',
      '-an',
      `${base}.webp`,
    ]);
    if (statSync(`${base}.webp`).size <= MAX_BYTES) break;
  }
  return {
    webp: `${base}.webp`,
    webpBytes: statSync(`${base}.webp`).size,
    png: `${base}.png`,
    pngBytes: statSync(`${base}.png`).size,
    seconds: Number((end - start).toFixed(1)),
    marks,
    frames,
  };
}

const work = keep ?? mkdtempSync(path.join(os.tmpdir(), 'coxinha-welcome-demo-'));
const server = await devServer();
const browser = await launch();
try {
  for (const locale of locales) {
    const take = await record(browser, server.url, locale, path.join(work, locale));
    console.log(locale, encode(take, locale, work));
  }
} finally {
  await browser.close();
  server.stop();
  if (!keep) rmSync(work, { recursive: true, force: true });
}
