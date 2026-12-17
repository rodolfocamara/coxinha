#!/usr/bin/env node
// Screenshots of the main pages at several window states, for a UX review.
//   node tools/ui-native/tour.mjs --profile DIR --out DIR
import { mkdirSync } from 'node:fs';
import { connect } from './wk.mjs';

const arg = (name) => process.argv[process.argv.indexOf(name) + 1];
const profile = arg('--profile');
const out = arg('--out');
mkdirSync(out, { recursive: true });
const app = await connect({ profile });
// Rail buttons by position, so the tour works in any UI language.
const pages = [
  ['today', 0],
  ['meetings', 1],
  ['workspace', 2],
  ['people', 3],
  ['settings', 6],
];
const rail = (index) => app.evaluate(`document.querySelectorAll('nav button')[${index}].click()`);
await app.wait(1500);
await app.shot(`${out}/00-first-screen.png`);
console.log(
  'first screen:',
  await app.evaluate('location.pathname'),
  '|',
  (await app.text()).slice(0, 300).replace(/\n+/g, ' / ')
);
for (const [state, apply] of [
  ['default', async () => app.resize(1200, 800)],
  ['max', async () => app.maximize()],
  ['min', async () => app.resize(800, 600)],
]) {
  await apply();
  const size = await app.evaluate('innerWidth + "x" + innerHeight');
  for (const [slug, label] of pages) {
    try {
      await rail(label);
      await app.wait(700);
      await app.shot(`${out}/${state}-${slug}.png`);
      const overflow = await app.evaluate(
        '[document.documentElement.scrollWidth > innerWidth, [...document.querySelectorAll("*")].filter(e => e.scrollWidth > e.clientWidth + 1 && getComputedStyle(e).overflowX === "visible" && e.clientWidth > 0).length]'
      );
      console.log(state, size, slug, 'h-overflow', JSON.stringify(overflow));
    } catch (e) {
      console.log(state, slug, 'ERR', e.message);
    }
  }
}
app.close();
