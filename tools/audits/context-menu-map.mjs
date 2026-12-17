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
const excludedFiles = new Set(inventory.excludedTestAndHarnessFiles);
const excluded = (file) => excludedFiles.has(file);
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
for (const entry of [...inventory.additionalEvidence, ...inventory.dependencyEvidence])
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
assert.equal(
  new Set(actualSettings.map((entry) => entry.section)).size,
  inventory.summary.settingsPages
);
assert.equal(inventory.settings.length, inventory.summary.settingsRows);
function checkPolicy(entry) {
  assert.ok(entry.recommendation.trim());
  assert.ok(entry.menus?.length, `Missing policy for ${entry.id ?? entry.target ?? entry.type}`);
  for (const menu of entry.menus) assert.ok(catalog.has(menu), `Unknown policy: ${menu}`);
}
for (const entry of inventory.settings) checkPolicy(entry);
const parse = (file) => ts.createSourceFile(file, read(file), ts.ScriptTarget.Latest, true);
const unwrap = (node) =>
  ts.isAsExpression(node) || ts.isSatisfiesExpression(node) ? unwrap(node.expression) : node;
let defaultBlocks = [];
function findDefaultBlocks(node) {
  if (ts.isVariableDeclaration(node) && node.name.getText() === 'defaultBlockSpecs')
    defaultBlocks = unwrap(node.initializer).properties.map((property) => property.name.getText());
  ts.forEachChild(node, findDefaultBlocks);
}
findDefaultBlocks(parse('node_modules/@blocknote/core/src/blocks/defaultBlocks.ts'));
let customBlocks = [];
function findCustomBlocks(node) {
  if (ts.isPropertyAssignment(node) && node.name.getText() === 'blockSpecs')
    customBlocks = node.initializer.properties
      .filter(ts.isPropertyAssignment)
      .map((property) => property.name.getText());
  ts.forEachChild(node, findCustomBlocks);
}
findCustomBlocks(parse('src/features/notes/NoteEditor.tsx'));
assert.deepEqual(
  inventory.editorBlocks.map((entry) => entry.type).sort(),
  [...defaultBlocks, ...customBlocks].sort()
);
assert.equal(defaultBlocks.length, inventory.summary.blockNoteDefaultBlockTypes);
assert.equal(customBlocks.length, inventory.summary.customBlockRenderers);
for (const entry of [
  ...inventory.nativeSurfaces,
  ...inventory.editorBlocks,
  ...inventory.librarySurfaces,
])
  checkPolicy(entry);
assert.deepEqual(
  inventory.nativeSurfaces.flatMap((entry) => entry.menus).sort(),
  ['G01', ...[...catalog].filter((id) => /^N/.test(id))].sort()
);
assert.deepEqual(
  inventory.librarySurfaces.map((entry) => entry.id).sort(),
  [...catalog].filter((id) => /^L/.test(id)).sort()
);
for (const entry of inventory.librarySurfaces)
  assert.equal(digest(entry.source), entry.sha256, `Library source changed: ${entry.source}`);
assert.equal(inventory.nativeSurfaces.length, inventory.summary.nativeSurfaces);
assert.equal(inventory.librarySurfaces.length, inventory.summary.librarySurfaces);
// Route layout and index declarations may describe the same normalized path.
const declarations = new Map();
function findRoutes(node) {
  if (
    ts.isVariableDeclaration(node) &&
    ts.isCallExpression(node.initializer) &&
    node.initializer.expression.getText() === 'createRoute'
  ) {
    const properties = node.initializer.arguments[0].properties;
    const prop = (name) => properties.find((entry) => entry.name?.getText() === name)?.initializer;
    declarations.set(node.name.getText(), {
      path: prop('path').text,
      parent: prop('getParentRoute').body.getText(),
    });
  }
  ts.forEachChild(node, findRoutes);
}
findRoutes(parse('src/router.tsx'));
function routePath(name) {
  if (name === 'rootRoute') return '';
  const entry = declarations.get(name);
  assert.ok(entry, `Unknown route parent: ${name}`);
  return `${routePath(entry.parent)}/${entry.path}`.replace(/\/+/g, '/').replace(/\/$/, '') || '/';
}
const actualRoutes = [...new Set([...declarations.keys()].map(routePath))].sort();
assert.deepEqual(inventory.routes.map((entry) => entry.path).sort(), actualRoutes);
for (const entry of inventory.routes) assert.ok(entry.recommendation.trim());
assert.equal(actualRoutes.length, inventory.summary.routes);
assert.ok(
  !/\*\*(E\/A|A\/N|N\/A)\*\*/.test(report),
  'Each action needs a single E/A/N classification'
);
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
      librarySurfaces: inventory.librarySurfaces.length,
      routes: actualRoutes.length,
      missingFiles: production.filter(
        (file) => !inventory.files.some((entry) => entry.file === file)
      ).length,
      componentsWithoutPolicy: inventory.files
        .flatMap((entry) => entry.components)
        .filter((entry) => !entry.menus.length || !entry.recommendation.trim()).length,
      structuralStatus: 'passed',
      semanticCoverage:
        'Not proven by this auditor; manual review and runtime acceptance are separate',
    },
    null,
    2
  )
);
