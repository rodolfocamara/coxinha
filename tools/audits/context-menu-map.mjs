/** Verify the bounded context-menu inventory against the audited source tree. */
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import ts from 'typescript';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
const reportPath = 'docs/reports/2026-11-08-context-menu-map.md';
const inventoryPath = 'docs/reports/2026-11-08-context-menu-inventory.json';
const read = (file) => fs.readFileSync(path.join(root, file), 'utf8');
const digest = (file) =>
  createHash('sha256')
    .update(fs.readFileSync(path.join(root, file)))
    .digest('hex');
const inventory = JSON.parse(read(inventoryPath));
const report = read(reportPath);
const catalog = new Set([...report.matchAll(/\| ([A-Z]\d\d) ·/g)].map((match) => match[1]));
const all = ts.sys
  .readDirectory(path.join(root, 'src'), ['.tsx'])
  .map((file) => path.relative(root, file));
const excluded = (file) => /(\.test\.|\/test\/|\.harness\.|TestHarness|\/testing\.tsx$)/.test(file);
const production = all.filter((file) => !excluded(file)).sort();
assert.deepEqual(
  inventory.files.map((entry) => entry.file).sort(),
  production,
  'Missing or extra product files'
);
assert.deepEqual(inventory.excludedTestAndHarnessFiles, all.filter(excluded).sort());
let count = 0;
for (const entry of inventory.files) {
  assert.equal(digest(entry.file), entry.sha256, `Source changed: ${entry.file}`);
  const source = ts.createSourceFile(
    entry.file,
    read(entry.file),
    ts.ScriptTarget.Latest,
    true,
    ts.ScriptKind.TSX
  );
  const actual = [];
  function containsJsx(node) {
    let found = false;
    function visit(child) {
      if (ts.isJsxElement(child) || ts.isJsxSelfClosingElement(child) || ts.isJsxFragment(child))
        found = true;
      else ts.forEachChild(child, visit);
    }
    visit(node);
    return found;
  }
  function visit(node) {
    let name;
    if ((ts.isFunctionDeclaration(node) || ts.isClassDeclaration(node)) && node.name)
      name = node.name.text;
    if (ts.isVariableDeclaration(node) && ts.isIdentifier(node.name)) name = node.name.text;
    if (name && /^[A-Z]/.test(name) && containsJsx(node)) {
      actual.push({
        name,
        line: source.getLineAndCharacterOfPosition(node.getStart(source)).line + 1,
      });
    }
    ts.forEachChild(node, visit);
  }
  visit(source);
  assert.deepEqual(
    entry.components.map(({ name, line }) => ({ name, line })),
    actual,
    `Component inventory changed: ${entry.file}`
  );
  for (const component of entry.components) {
    assert.ok(
      component.recommendation.trim(),
      `No recommendation: ${entry.file}:${component.name}`
    );
    assert.ok(component.menus.length);
    for (const menu of component.menus) assert.ok(catalog.has(menu), `Unknown menu ${menu}`);
    assert.ok(
      report.includes(`../../${entry.file}#L${component.line}`),
      `Missing report reference: ${entry.file}`
    );
    count++;
  }
  assert.ok(entry.moduleRecommendation.trim());
  for (const menu of entry.moduleMenus) assert.ok(catalog.has(menu));
}
for (const entry of inventory.additionalEvidence)
  assert.equal(digest(entry.file), entry.sha256, `Evidence changed: ${entry.file}`);
const settings = ts.createSourceFile(
  'settingsIndex.ts',
  read('src/features/settings/settingsIndex.ts'),
  ts.ScriptTarget.Latest,
  true
);
let actualSettings = [];
function findSettings(node) {
  if (ts.isVariableDeclaration(node) && node.name.getText(settings) === 'SETTINGS_ROWS') {
    actualSettings = node.initializer.elements.map((row) => ({
      section: row.arguments[0].text,
      id: row.arguments[1].text,
    }));
  }
  ts.forEachChild(node, findSettings);
}
findSettings(settings);
assert.deepEqual(
  inventory.settings.map(({ section, id }) => ({ section, id })),
  actualSettings
);
assert.equal(new Set(inventory.settings.map((entry) => entry.section)).size, 9);
assert.equal(inventory.settings.length, inventory.summary.settingsRows);
for (const entry of inventory.settings) assert.ok(entry.recommendation.trim());
assert.equal(inventory.editorBlocks.length, 15);
assert.equal(inventory.nativeSurfaces.length, 4);
for (const entry of [...inventory.nativeSurfaces, ...inventory.editorBlocks, ...inventory.routes]) {
  assert.ok(entry.recommendation.trim());
  for (const menu of entry.menus) assert.ok(catalog.has(menu));
}
for (const match of report.matchAll(/\]\(\.\.\/\.\.\/([^#)]+)(?:#L(\d+))?\)/g)) {
  assert.ok(fs.existsSync(path.join(root, match[1])), `Broken source link: ${match[1]}`);
  if (match[2])
    assert.ok(
      Number(match[2]) <= read(match[1]).split('\n').length,
      `Invalid source line: ${match[1]}`
    );
}
assert.equal(count, inventory.summary.namedJsxComponents);
assert.equal(production.length, inventory.summary.productionTsxFiles);
assert.equal(catalog.size, inventory.summary.catalogMenuPolicies);
console.log(
  JSON.stringify(
    {
      files: production.length,
      components: count,
      menuPolicies: catalog.size,
      settings: actualSettings.length,
      editorBlocks: inventory.editorBlocks.length,
      nativeSurfaces: inventory.nativeSurfaces.length,
      unmapped: 0,
      status: 'passed',
    },
    null,
    2
  )
);
