// The docs every edition owes, checked against a checkout: the contract's `docs` requirements D1
// to D6 (decision 184), read with the edition's own `docs` block. D7 is checked by each edition's
// release workflow, D8 by the docs site's build, and D9 and D10 by each edition's own build, which
// runs its examples (decision 186) and refuses a contract number in its reference (decision 210), so
// they're listed, not checked, here.
//
//   node scripts/docs-check.mjs <edition> [--repo DIR] [--contract FILE] [--latest X.Y.Z]
//
// The repository is the working directory unless --repo names it; the contract is the v1.json
// beside this script, as an edition pins the two (contract/), else proptastic's own. D5 reads the
// edition's latest release from the repository's tags, so a checkout needs them (fetch-depth 0);
// --latest gives it instead.
//
// It fails on a requirement the edition's adoption says is implemented and that doesn't hold, so a
// lag is a pending entry with its cards and target, which `contract.mjs release` holds a release
// to, and a red build once it's claimed. A pending one is checked and listed, never failed on; one
// that holds is listed too, to be marked implemented in the contract.
//
// Node with no dependencies, as contract.mjs, so an edition needs only node on its path.
import { execFileSync } from 'node:child_process';
import { existsSync, readFileSync, realpathSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const BESIDE = fileURLToPath(new URL('./v1.json', import.meta.url));
const HOME = fileURLToPath(new URL('../contract/v1.json', import.meta.url));
const TAG = /^v?(?<version>\d+\.\d+\.\d+)$/;
const FENCE = /^(?<fence>`{3,}|~{3,})(?<info>.*)$/;
const MARKER = /^<!-- (?:snippet|lines of snippet|output|capture|passes|throws): .+ -->$/;
/** The requirements this script checks; the rest are checked where the contract says. */
export const CHECKED = ['D1', 'D2', 'D3', 'D4', 'D5', 'D6'];

/** The contract the script is pinned beside, else proptastic's own. */
export function contractFile() {
  return existsSync(BESIDE) ? BESIDE : HOME;
}

/** The requirement `id` of the contract's `docs` section. */
function requirement(contract, id) {
  const found = (contract.docs?.requirements ?? []).find((r) => r.id === id);
  if (!found) throw new Error(`the contract has no docs requirement ${id}`);
  return found;
}

/** `text` with `{label}`, `{language}` and `{reference}` filled in from the edition's `docs` block. */
function filled(text, docs) {
  return text
    .replaceAll('{label}', docs.label)
    .replaceAll('{language}', docs.language)
    .replaceAll('{reference}', docs.reference.replace(/[^/]*\{version\}.*/, ''));
}

/** `text` with each character a regular expression reads as syntax escaped. */
function escaped(text) {
  return text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
}

/**
 * A Markdown file read line by line: the lines outside fenced code, so a `#` in code isn't a
 * heading, and each fence that opens a block, with its language and the line above it, blank
 * lines skipped.
 */
function markdown(text) {
  const lines = text.split('\n');
  const prose = [];
  const blocks = [];
  let open = null;
  lines.forEach((line, index) => {
    const fence = FENCE.exec(line);
    if (open) {
      const closes = fence && fence.groups.fence[0] === open[0] && fence.groups.fence.length >= open.length && !fence.groups.info.trim();
      if (closes) open = null;
    } else if (fence) {
      open = fence.groups.fence;
      let above = index - 1;
      while (above >= 0 && !lines[above].trim()) above--;
      blocks.push({ language: fence.groups.info.trim().split(/\s+/)[0], line: index + 1, above: above >= 0 ? lines[above].trim() : '' });
    } else {
      prose.push(line);
    }
  });
  return { prose, blocks };
}

/** The headings of a Markdown file, `##` and deeper, in order, without their hashes. */
export function headings(text) {
  // A closing run of #s follows a space, as CommonMark has it, so `## A property in C#` keeps its #.
  return markdown(text)
    .prose.map((line) => /^#{2,6}\s+(?<title>.+?)(?:\s+#+)?\s*$/.exec(line)?.groups.title)
    .filter(Boolean);
}

/** The fenced blocks of a Markdown file: each one's language, line and the marker line above it. */
export function fences(text) {
  return markdown(text).blocks;
}

/** D1: the files every edition has. */
export function filesProblems(contract, exists) {
  return requirement(contract, 'D1')
    .files.filter((file) => !exists(file))
    .map((file) => `there's no ${file}`);
}

/**
 * D2: the README's headings and links. A link to one of the repository's files, `CHANGELOG.md`, may
 * be the file's address in the repository, `<repository>/blob/main/CHANGELOG.md`, as a README a
 * package registry shows away from the repository needs.
 */
export function readmeProblems(contract, docs, readme, repository = undefined) {
  const { headings: wanted, links } = requirement(contract, 'D2');
  const have = headings(readme);
  const found = wanted.map((heading) => filled(heading, docs)).filter((heading) => !have.includes(heading)).map((heading) => `README.md has no heading "${heading}"`);
  const targets = [...readme.matchAll(/\]\((?<target>[^)\s]+)(?:\s+"[^"]*")?\)|^\[[^\]]+\]:\s*(?<reference>\S+)/gm)].map((m) => m.groups.target ?? m.groups.reference);
  for (const link of links.map((link) => filled(link, docs))) {
    const linked = (target) =>
      target === link || target.startsWith(link) || (repository !== undefined && !link.includes(':') && new RegExp(`^${escaped(repository)}/blob/[^/]+/${escaped(link)}$`).test(target));
    if (!targets.some(linked)) found.push(`README.md doesn't link ${link}`);
  }
  return found;
}

/** D3's shape: each block in the edition's language follows a marker its docs harness runs. */
export function heldProblems(docs, readme) {
  return fences(readme)
    .filter(({ language }) => language === docs.language)
    .filter(({ above }) => !MARKER.test(above))
    .map(({ line }) => `README.md line ${line}: a ${docs.language} block with no <!-- snippet: … --> or <!-- capture: … --> marker above it for ${docs.heldBy} to run`);
}

/** D4: CONTRIBUTING's headings, in the contract's order, an edition's own between them. */
export function contributingProblems(contract, contributing) {
  const wanted = requirement(contract, 'D4').headings;
  const have = headings(contributing);
  const found = wanted.filter((heading) => !have.includes(heading)).map((heading) => `CONTRIBUTING.md has no heading "${heading}"`);
  if (found.length > 0) return found;
  const order = have.filter((heading) => wanted.includes(heading));
  return order.join('\n') === wanted.join('\n') ? [] : [`CONTRIBUTING.md's headings aren't in the contract's order: ${wanted.join(', ')}`];
}

/** The latest release among `tags`, X.Y.Z, or none. */
export function latest(tags) {
  const versions = tags.map((tag) => TAG.exec(tag.trim())?.groups.version).filter(Boolean);
  return versions.sort((a, b) => compare(b, a))[0];
}

function compare(a, b) {
  const [x, y] = [a, b].map((v) => v.split('.').map(Number));
  for (let at = 0; at < 3; at++) if (x[at] !== y[at]) return x[at] < y[at] ? -1 : 1;
  return 0;
}

/** D5: main's changelog has its Unreleased section and the latest release's. */
export function changelogProblems(changelog, version) {
  const have = headings(changelog);
  const found = [];
  if (!have.includes('Unreleased')) found.push('CHANGELOG.md has no "## Unreleased" section');
  if (!version) {
    found.push('the repository has no release tag to check CHANGELOG.md against: fetch its tags, or give --latest');
  } else if (!have.some((heading) => heading.startsWith(`${version} (`) && heading.endsWith(')'))) {
    found.push(`CHANGELOG.md has no "## ${version} (<date>)" section, though ${version} is released: merge the release's changelog back to main`);
  }
  return found;
}

/** D6's settings: the lint that fails a public declaration with no doc comment, and the reference build. */
export function lintProblems(docs, read) {
  const found = [];
  for (const [name, setting] of [['lint', docs.lint], ['referenceBuild', docs.referenceBuild]]) {
    const text = read(setting.file);
    if (text === undefined) {
      found.push(`there's no ${setting.file}, where docs.${name} is`);
      continue;
    }
    for (const has of setting.has) if (!text.includes(has)) found.push(`${setting.file} doesn't have ${has} (docs.${name})`);
    if (setting.lacks && text.includes(setting.lacks)) found.push(`${setting.file} has ${setting.lacks}, which docs.${name} says it lacks`);
  }
  return found;
}

/** What doesn't hold of D1 to D6 for `edition` in the repository `repo` reads, by id. */
export function check(contract, edition, repo) {
  const docs = contract.editions?.[edition]?.docs;
  if (!docs) throw new Error(`the contract has no docs block for ${edition}`);
  const readme = repo.read('README.md') ?? '';
  return {
    D1: filesProblems(contract, (file) => repo.read(file) !== undefined),
    D2: readmeProblems(contract, docs, readme, contract.editions[edition].repository),
    D3: heldProblems(docs, readme),
    D4: contributingProblems(contract, repo.read('CONTRIBUTING.md') ?? ''),
    D5: changelogProblems(repo.read('CHANGELOG.md') ?? '', repo.latest),
    D6: lintProblems(docs, repo.read),
  };
}

/** The repository at `dir`: its files, read, and its latest release, from its tags unless given. */
export function repository(dir, latestRelease) {
  const read = (file) => {
    const path = join(dir, file);
    return existsSync(path) ? readFileSync(path, 'utf8') : undefined;
  };
  const tags = () => execFileSync('git', ['-C', dir, 'tag', '--list'], { encoding: 'utf8' }).split('\n');
  return { read, latest: latestRelease ?? latest(tags()) };
}

/** The lines to print, and whether the check fails: an implemented requirement that doesn't hold. */
export function verdict(contract, edition, found) {
  const adoption = contract.editions[edition].adoption ?? {};
  const lines = [];
  let failed = false;
  for (const id of CHECKED) {
    const entry = adoption[id];
    const problems = found[id];
    if (!entry) {
      lines.push(`docs-check: ${edition} has no adoption entry for ${id}: add it to editions.${edition}.adoption`);
      failed = true;
    } else if (entry.state === 'implemented') {
      if (problems.length === 0) lines.push(`docs-check: ${id} holds`);
      for (const problem of problems) lines.push(`docs-check: ${id} is implemented, but ${problem}`);
      failed ||= problems.length > 0;
    } else {
      const why = `pending for ${entry.target} (${(entry.cards ?? []).join(', ')})`;
      if (problems.length === 0) lines.push(`docs-check: ${id} is ${why}, and holds now: mark it implemented in the contract`);
      for (const problem of problems) lines.push(`docs-check: ${id} is ${why}: ${problem}`);
    }
  }
  for (const { id } of contract.docs.requirements.filter(({ id }) => !CHECKED.includes(id))) {
    const entry = adoption[id];
    lines.push(`docs-check: ${id} is ${entry?.state === 'pending' ? `pending for ${entry.target}` : (entry?.state ?? 'unsaid')}, checked elsewhere`);
  }
  return { lines, failed };
}

export function main(args) {
  const option = (name) => {
    const at = args.indexOf(name);
    return at >= 0 ? args[at + 1] : undefined;
  };
  const edition = args.find((arg, index) => !arg.startsWith('--') && !args[index - 1]?.startsWith('--'));
  if (!edition) throw new Error('usage: docs-check.mjs <edition> [--repo DIR] [--contract FILE] [--latest X.Y.Z]');
  const contract = JSON.parse(readFileSync(option('--contract') ?? contractFile(), 'utf8'));
  const repo = repository(option('--repo') ?? process.cwd(), option('--latest'));
  const { lines, failed } = verdict(contract, edition, check(contract, edition, repo));
  for (const line of lines) console.log(line);
  if (failed) console.error(`docs-check: ${edition}'s docs don't hold what its adoption says they do`);
  return failed ? 1 : 0;
}

if (process.argv[1] && realpathSync(process.argv[1]) === realpathSync(fileURLToPath(import.meta.url))) {
  try {
    process.exitCode = main(process.argv.slice(2));
  } catch (error) {
    console.error(`docs-check: ${error.message}`);
    process.exitCode = 2;
  }
}
