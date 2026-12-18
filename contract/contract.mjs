// The editions' contract's own tooling, one implementation every edition calls: the Java edition
// from here, the others against their pinned copy of contract/v1.json. ContractTest holds Java's
// words, types and files to the contract; this holds what every edition shares, how far each has
// come (`adoption`, decision 112), the conformance scenarios' shape (decision 113) and the docs'
// requirements' (decision 184), which scripts/docs-check.mjs checks against an edition's checkout.
//
//   node scripts/contract.mjs check [--contract FILE]
//       Each edition with bindings has an adoption entry for every difference it binds or that
//       names it, for every conformance scenario and for every docs requirement, and no other,
//       and a `docs` block saying what docs-check reads; an implemented entry names
//       its pull requests or the release it shipped in; a pending one its cards and target. A
//       retired difference, `retired` saying when and why, is owed by no edition and keeps its
//       id, which old pull requests, changelogs and cards cite, so it's never deleted or reused.
//   node scripts/contract.mjs release <edition> <X.Y.Z> [--contract FILE]
//       The release rule: no edition releases X.Y.Z with an entry pending for X.Y.Z or earlier.
//
// Node with no dependencies, so an edition needs only node on its path.
import { readFileSync, realpathSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

const HERE = fileURLToPath(new URL('../contract/v1.json', import.meta.url));
const VERSION = /^\d+\.\d+\.\d+$/;
const PULL_REQUEST = /^[\w.-]+\/[\w.-]+#\d+$/;

/** The contract at `file`, this repository's own when none is named. */
export function load(file = HERE) {
  return JSON.parse(readFileSync(file, 'utf8'));
}

/** The editions, by name, in the order the contract lists them. */
export function editions(contract) {
  return Object.keys(contract.editions ?? {});
}

/** The ids `edition`'s adoption must have: the differences it binds or that name it, but retired ones, the scenarios, then the docs' requirements. */
export function owed(contract, edition) {
  const differences = contract.differences
    .filter((d) => !Object.hasOwn(d, 'retired'))
    .filter((d) => d.each === true || (d.editions ?? []).includes(edition))
    .map((d) => d.id);
  return [...differences, ...scenarios(contract).map((s) => s.id), ...requirements(contract).map((r) => r.id)];
}

function scenarios(contract) {
  return contract.conformance?.scenarios ?? [];
}

function requirements(contract) {
  return contract.docs?.requirements ?? [];
}

/** -1, 0 or 1 as version `a` is before, at or after `b`, both X.Y.Z. */
export function compareVersions(a, b) {
  const [x, y] = [a, b].map((v) => v.split('.').map(Number));
  for (let at = 0; at < 3; at++) if (x[at] !== y[at]) return x[at] < y[at] ? -1 : 1;
  return 0;
}

/** What's wrong with the contract's adoption and scenarios, each as a sentence. */
export function problems(contract) {
  const found = [...scenarioProblems(contract), ...requirementProblems(contract)];
  const states = contract.adoption?.states ?? [];
  if (states.join() !== 'implemented,pending') found.push('adoption.states must be implemented and pending');
  for (const edition of editions(contract)) {
    const entry = contract.editions[edition];
    if (entry.status === 'planned') {
      if (entry.adoption) found.push(`${edition} is planned, so it has no adoption yet`);
      continue;
    }
    if (!entry.adoption) {
      found.push(`${edition} has bindings but no adoption: add editions.${edition}.adoption`);
      continue;
    }
    found.push(...adoptionProblems(contract, edition, entry.adoption));
    found.push(...docsBlockProblems(edition, entry.docs));
  }
  return found;
}

/** The docs' requirements: each a D id of its own, with what docs-check reads for the ones it checks. */
function requirementProblems(contract) {
  const found = [];
  const taken = new Set([...contract.differences.map((d) => d.id), ...scenarios(contract).map((s) => s.id)]);
  const seen = new Set();
  for (const requirement of requirements(contract)) {
    const id = requirement.id;
    if (!/^D\d+$/.test(id ?? '')) found.push(`the docs requirement ${JSON.stringify(id)} needs an id D1, D2 and on`);
    if (seen.has(id)) found.push(`the docs requirement id ${id} is used twice`);
    if (taken.has(id)) found.push(`the docs requirement id ${id} is a difference's or a scenario's too`);
    seen.add(id);
    for (const field of ['title', 'summary']) {
      if (typeof requirement[field] !== 'string' || !requirement[field].trim()) found.push(`the docs requirement ${id} has no ${field}`);
    }
    for (const field of ['files', 'headings', 'links']) {
      const list = requirement[field];
      if (Object.hasOwn(requirement, field) && (!Array.isArray(list) || list.length === 0 || !list.every((item) => typeof item === 'string' && item.trim()))) {
        found.push(`the docs requirement ${id}'s ${field} must each be a string, at least one`);
      }
    }
  }
  for (const [id, field] of [['D1', 'files'], ['D2', 'headings'], ['D2', 'links'], ['D4', 'headings']]) {
    const requirement = requirements(contract).find((r) => r.id === id);
    if (requirement && !Object.hasOwn(requirement, field)) found.push(`the docs requirement ${id} has no ${field}, which docs-check reads`);
  }
  return found;
}

/** An edition's `docs` block: what docs-check reads for it, when the contract has requirements. */
function docsBlockProblems(edition, docs) {
  if (!docs) return [`${edition} has no docs block: add editions.${edition}.docs`];
  const found = [];
  for (const field of ['label', 'language', 'heldBy', 'reference']) {
    if (typeof docs[field] !== 'string' || !docs[field].trim()) found.push(`${edition}'s docs block has no ${field}`);
  }
  if (typeof docs.reference === 'string' && !docs.reference.startsWith('https://')) found.push(`${edition}'s docs.reference must be an https URL`);
  if (typeof docs.reference === 'string' && !docs.reference.includes('{version}')) found.push(`${edition}'s docs.reference must say where {version} goes`);
  for (const field of ['lint', 'referenceBuild']) {
    const setting = docs[field];
    const has = setting?.has;
    if (typeof setting?.file !== 'string' || !setting.file.trim() || !Array.isArray(has) || has.length === 0 || !has.every((text) => typeof text === 'string' && text)) {
      found.push(`${edition}'s docs.${field} must name a file and what it has`);
    }
  }
  return found;
}

function scenarioProblems(contract) {
  const found = [];
  const differences = new Set(contract.differences.map((d) => d.id));
  for (const difference of contract.differences) {
    if (Object.hasOwn(difference, 'retired') && (typeof difference.retired !== 'string' || !difference.retired.trim())) {
      found.push(`the difference ${difference.id} is retired: say when and why`);
    }
  }
  const seen = new Set();
  for (const scenario of scenarios(contract)) {
    if (seen.has(scenario.id)) found.push(`the scenario id ${scenario.id} is used twice`);
    if (differences.has(scenario.id)) found.push(`the scenario id ${scenario.id} is a difference's too`);
    seen.add(scenario.id);
    for (const field of ['summary', 'draws', 'check']) {
      if (typeof scenario[field] !== 'string' || !scenario[field].trim()) found.push(`the scenario ${scenario.id} has no ${field}`);
    }
    const report = scenario.report;
    if (!Array.isArray(report) || report.length === 0 || !report.every((line) => typeof line === 'string')) {
      found.push(`the scenario ${scenario.id}'s report must be its lines, at least one`);
    }
  }
  return found;
}

function adoptionProblems(contract, edition, adoption) {
  const found = [];
  const ids = owed(contract, edition);
  for (const id of ids) if (!Object.hasOwn(adoption, id)) found.push(`${edition} doesn't say how far ${id} is: add it to editions.${edition}.adoption`);
  for (const id of Object.keys(adoption)) if (!ids.includes(id)) found.push(`editions.${edition}.adoption has ${id}, which isn't a difference it binds, a scenario or a docs requirement`);
  for (const [id, entry] of Object.entries(adoption)) found.push(...entryProblems(`${edition}'s ${id}`, entry));
  return found;
}

function entryProblems(name, entry) {
  const found = [];
  const prs = entry.prs ?? [];
  if (!Array.isArray(prs) || !prs.every((pr) => PULL_REQUEST.test(pr))) found.push(`${name}'s prs must each be owner/repo#N`);
  if (entry.state === 'implemented') {
    if (prs.length === 0 && !VERSION.test(entry.since ?? '')) found.push(`${name} is implemented: name the pull requests that made it true (prs) or the release it shipped in (since)`);
    for (const field of ['cards', 'target', 'left']) if (Object.hasOwn(entry, field)) found.push(`${name} is implemented, so it has no ${field}`);
  } else if (entry.state === 'pending') {
    const cards = entry.cards ?? [];
    if (!Array.isArray(cards) || cards.length === 0 || !cards.every((card) => typeof card === 'string' && card.trim())) found.push(`${name} is pending: name the cards that will make it true`);
    if (!VERSION.test(entry.target ?? '')) found.push(`${name} is pending: give it a target release, X.Y.Z`);
    if (Object.hasOwn(entry, 'left') && !(typeof entry.left === 'string' && entry.left.trim())) found.push(`${name}'s left says nothing`);
    if (Object.hasOwn(entry, 'since')) found.push(`${name} is pending, so it has no since`);
  } else {
    found.push(`${name}'s state is ${JSON.stringify(entry.state)}, not implemented or pending`);
  }
  return found;
}

/** What stops `edition` releasing `version`, each as a sentence: the release rule. */
export function releaseProblems(contract, edition, version) {
  const entry = contract.editions?.[edition];
  if (!entry) return [`the contract has no edition ${edition}`];
  if (!entry.adoption) return [`${edition} has no adoption, so it has nothing to release`];
  const found = [];
  for (const [id, adopted] of Object.entries(entry.adoption)) {
    if (adopted.state === 'pending' && VERSION.test(adopted.target ?? '') && compareVersions(adopted.target, version) <= 0) {
      const cards = (adopted.cards ?? []).join(', ');
      found.push(`${id} is pending for ${edition}, planned for ${adopted.target} (${cards}): finish it, or give it a target after ${version} and say why`);
    }
  }
  return found;
}

function report(found, ok) {
  if (found.length === 0) {
    console.log(`contract: ${ok}`);
    return 0;
  }
  for (const problem of found) console.error(`contract: ${problem}`);
  return 1;
}

export function main(args) {
  const at = args.indexOf('--contract');
  const file = at >= 0 ? args[at + 1] : undefined;
  const rest = at >= 0 ? args.filter((_, index) => index !== at && index !== at + 1) : args;
  const [command, edition, version] = rest;
  switch (command) {
    case 'check':
      return report(problems(load(file)), 'every edition says how far each difference, scenario and docs requirement is');
    case 'release':
      if (!edition || !VERSION.test(version ?? '')) throw new Error('usage: contract.mjs release <edition> <X.Y.Z> [--contract FILE]');
      return report(releaseProblems(load(file), edition, version), `${edition} ${version} has nothing pending for it`);
    default:
      throw new Error('usage: contract.mjs check | release <edition> <X.Y.Z> [--contract FILE]');
  }
}

if (process.argv[1] && realpathSync(process.argv[1]) === realpathSync(fileURLToPath(import.meta.url))) {
  try {
    process.exitCode = main(process.argv.slice(2));
  } catch (error) {
    console.error(`contract: ${error.message}`);
    process.exitCode = 2;
  }
}
