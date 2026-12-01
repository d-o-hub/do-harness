// Reporter: Node's `node:test` event stream -> one `COVERAGE:` scenario report.
//
// Opt-in fixture, not a dependency. An adopting repository points a sensor at it:
//
//	node --test --test-reporter=./integrations/scenario-runners/node/reporter.mjs \
//	  --test-reporter-destination=stdout test/
//
// Contract:
//   - Only `test:pass` and `test:fail` records whose `details.type` is `test`
//     become rows; `test:start`, suite records, and `test:diagnostic` only
//     contribute. A skipped or todo record maps to `skipped`, so it can never
//     satisfy a scenario.
//   - The identity is `<file>::<name>` — path-qualified, because two test files
//     may declare the same test name.
//   - The branch comes from the test's own assertion, emitted as a diagnostic:
//     `test('name', (t) => { t.diagnostic('SCENARIO_BRANCH: reject'); })`. Node
//     reports that diagnostic with the *test's* `file` and `line`, so it is
//     matched to the test by location — never by arrival order, and never
//     inferred from whether the test failed. A record without exactly one
//     matching marker emits no row, so the scenario reads `not_run`.

const MARKER = 'SCENARIO_BRANCH:';
const MAX_ROWS = 4096;

function branchOf(message) {
  if (typeof message !== 'string') return null;
  const at = message.indexOf(MARKER);
  if (at < 0) return null;
  const branch = message.slice(at + MARKER.length).trim();
  return branch === 'accept' || branch === 'reject' ? branch : null;
}

/** The location Node reports for a test and for that test's diagnostics. */
function locationOf(data) {
  if (!data || typeof data.file !== 'string' || typeof data.line !== 'number') return null;
  return `${data.file}#${data.line}`;
}

function identityOf(data) {
  if (!data || typeof data.name !== 'string' || data.name === '') return null;
  return `${data.file}::${data.name}`;
}

export function buildRows(events) {
  const rows = new Map();
  const markers = new Map();
  const occurrences = new Map();
  for (const event of events) {
    const { type, data } = event;
    if (type === 'test:diagnostic') {
      const location = locationOf(data);
      const branch = branchOf(data?.message);
      if (location !== null && branch !== null) {
        const seen = markers.get(location) ?? new Set();
        seen.add(branch);
        markers.set(location, seen);
      }
      continue;
    }
    if (type !== 'test:pass' && type !== 'test:fail') continue;
    if (data?.details?.type !== 'test') continue;
    const id = identityOf(data);
    if (id === null) continue;
    const location = locationOf(data);
    occurrences.set(location, (occurrences.get(location) ?? 0) + 1);
    const skipped = data.skip === true || data.todo === true;
    rows.set(id, {
      location,
      outcome: skipped ? 'skipped' : type === 'test:pass' ? 'passed' : 'failed',
    });
  }
  for (const row of rows.values()) {
    // Two tests on one line make the location ambiguous: no branch can be
    // attributed to either, so neither becomes a row.
    const seen = row.location === null || occurrences.get(row.location) > 1
      ? undefined
      : markers.get(row.location);
    delete row.location;
    row.branch = seen?.size === 1 ? [...seen][0] : null;
  }
  return rows;
}

export function render(rows) {
  const keys = [...rows.keys()].sort();
  const tests = [];
  for (const id of keys) {
    const { branch, outcome } = rows.get(id);
    // No branch assertion or no terminal record: not a demonstrable row.
    if (branch === null || outcome === null) continue;
    tests.push({ id, branch, outcome });
    if (tests.length === MAX_ROWS) break;
  }
  return `COVERAGE: ${JSON.stringify({ scenario_schema_version: 1, tests })}`;
}

export default async function* reporter(source) {
  const events = [];
  try {
    for await (const event of source) events.push(event);
  } catch (error) {
    // A failing source is the runner's own failure: propagate it rather than
    // yielding a partial report that could read as complete coverage.
    throw error;
  }
  yield render(buildRows(events));
}
