// Drives the real app started by session.sh through the WebKit inspector
// protocol: run JS in the page, take screenshots, resize or maximize the window
// inside the nested KWin.
//
//   import { connect } from './wk.mjs';
//   const app = await connect({ profile });
//   await app.click('Settings'); await app.shot('/tmp/settings.png');
import { execFileSync } from 'node:child_process';
import { readFileSync, writeFileSync, mkdtempSync } from 'node:fs';
import os from 'node:os';
import path from 'node:path';

const PORT = process.env.COXINHA_UI_NATIVE_PORT ?? '9333';

export async function connect({ profile } = {}) {
  const list = await (await fetch(`http://127.0.0.1:${PORT}/`)).text();
  const socket = [...list.matchAll(/\/socket\/\d+\/\d+\/WebPage/g)].map((m) => m[0]).pop();
  if (!socket) throw new Error('no inspectable page; is session.sh running?');
  const ws = new WebSocket(`ws://127.0.0.1:${PORT}${socket}`);
  let next = 1;
  let target = null;
  const outer = new Map();
  const inner = new Map();
  const ready = [];
  ws.onmessage = (event) => {
    const m = JSON.parse(event.data);
    if (m.method === 'Target.targetCreated' && m.params.targetInfo.type === 'page') {
      target = m.params.targetInfo.targetId;
      ready.splice(0).forEach((resolve) => resolve());
    }
    if (m.method === 'Target.dispatchMessageFromTarget') {
      const reply = JSON.parse(m.params.message);
      inner.get(reply.id)?.(reply);
      inner.delete(reply.id);
    }
    if (m.id && outer.has(m.id)) {
      outer.get(m.id)(m);
      outer.delete(m.id);
    }
  };
  await new Promise((resolve, reject) => {
    ws.onopen = resolve;
    ws.onerror = reject;
  });
  const raw = (method, params = {}) =>
    new Promise((resolve) => {
      const id = next++;
      outer.set(id, resolve);
      ws.send(JSON.stringify({ id, method, params }));
    });
  if (!target)
    await Promise.race([
      new Promise((resolve) => ready.push(resolve)),
      new Promise((resolve) => setTimeout(resolve, 2000)),
    ]);
  const send = (method, params = {}) => {
    if (!target) return raw(method, params);
    const id = next++;
    return new Promise((resolve) => {
      inner.set(id, resolve);
      raw('Target.sendMessageToTarget', {
        targetId: target,
        message: JSON.stringify({ id, method, params }),
      });
    });
  };

  const evaluate = async (expression) => {
    const r = await send('Runtime.evaluate', {
      expression,
      returnByValue: true,
      awaitPromise: true,
    });
    if (r.error || r.result?.wasThrown)
      throw new Error(JSON.stringify(r.error ?? r.result.result.description));
    return r.result.result.value;
  };
  const wait = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

  /** Clicks the first visible button, link, summary or role=button whose text or label contains `text`. */
  const click = async (text, { exact = false } = {}) => {
    const found = await evaluate(`(() => {
      const want = ${JSON.stringify(text)};
      const visible = (e) => { const r = e.getBoundingClientRect(); return r.width > 0 && r.height > 0; };
      const name = (e) => (e.getAttribute('aria-label') || e.textContent || '').trim();
      const el = [...document.querySelectorAll('button,a,summary,[role=button],[role=tab],[role=menuitem],[role=option]')]
        .filter(visible)
        .find((e) => ${exact} ? name(e) === want : name(e).includes(want));
      if (!el) return false;
      el.scrollIntoView({ block: 'center' });
      el.click();
      return true;
    })()`);
    if (!found) throw new Error(`nothing clickable named "${text}"`);
    await wait(500);
  };

  const shot = async (file) => {
    const { w, h } = await evaluate('({ w: innerWidth, h: innerHeight })');
    const r = await send('Page.snapshotRect', {
      x: 0,
      y: 0,
      width: w,
      height: h,
      coordinateSystem: 'Viewport',
    });
    writeFileSync(file, Buffer.from(r.result.dataURL.split(',')[1], 'base64'));
    return file;
  };

  /** Runs a KWin script on the app window inside the nested session (`w` is the window). */
  const kwin = (body) => {
    if (!profile) throw new Error('connect({ profile }) is needed for window control');
    const env = {
      ...process.env,
      DBUS_SESSION_BUS_ADDRESS: readFileSync(path.join(profile, 'logs/bus'), 'utf8').trim(),
    };
    const dir = mkdtempSync(path.join(os.tmpdir(), 'coxinha-kwin-'));
    const file = path.join(dir, 'script.js');
    writeFileSync(
      file,
      `for (const w of workspace.windowList()) { if (w.caption === 'Coxinha' || w.resourceClass === 'coxinha') { ${body} } }`
    );
    const name = `coxinha-ui-native-${Date.now()}`;
    const q = (...args) => execFileSync('qdbus6', args, { env, encoding: 'utf8' }).trim();
    const id = q('org.kde.KWin', '/Scripting', 'org.kde.kwin.Scripting.loadScript', file, name);
    q('org.kde.KWin', `/Scripting/Script${id}`, 'org.kde.kwin.Script.run');
    q('org.kde.KWin', '/Scripting', 'org.kde.kwin.Scripting.unloadScript', name);
  };

  return {
    evaluate,
    click,
    shot,
    wait,
    send,
    close: () => ws.close(),
    resize: async (width, height) => {
      kwin(
        `w.setMaximize(false, false); w.frameGeometry = { x: 0, y: 0, width: ${width}, height: ${height} };`
      );
      await wait(700);
    },
    maximize: async () => {
      kwin('w.setMaximize(true, true);');
      await wait(700);
    },
    /** Text of what is on screen, for checks without a screenshot. */
    text: () => evaluate('document.body.innerText'),
  };
}
