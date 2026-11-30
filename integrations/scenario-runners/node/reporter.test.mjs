// Hermetic proof for the reporter: run a real `node --test` and read the single
// COVERAGE line it emits. Skipped when the node:test reporter API is the older
// shape (the fixture is opt-in, never a gate on an unimplemented runner).
import assert from 'node:assert/strict';
import { execFile } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import path from 'node:path';
import test from 'node:test';
import { promisify } from 'node:util';

import { buildRows, render } from './reporter.mjs';

const run = promisify(execFile);
const here = path.dirname(fileURLToPath(import.meta.url));

// A test process inherits `NODE_TEST_CONTEXT` from the runner that started it;
// a nested `node --test` that keeps it produces no reporter output at all.
function childEnv() {
  const env = { ...process.env };
  delete env.NODE_TEST_CONTEXT;
  delete env.NODE_OPTIONS;
  return env;
}

function coverage(output) {
  const line = output
    .split('\n')
    .reverse()
    .find((candidate) => candidate.startsWith('COVERAGE: '));
  assert.ok(line, `no COVERAGE marker in:\n${output}`);
  return JSON.parse(line.slice('COVERAGE: '.length));
}

test('the reporter maps real node:test records to path-qualified rows', async () => {
  const { stdout } = await run(
    process.execPath,
    [
      '--test',
      `--test-reporter=${path.join(here, 'reporter.mjs')}`,
      '--test-reporter-destination=stdout',
      path.join(here, 'fixture.test.mjs'),
      path.join(here, 'fixture-second.test.mjs'),
    ],
    { env: childEnv() },
  );
  const report = coverage(stdout);
  assert.equal(report.scenario_schema_version, 1);
  const byId = new Map(report.tests.map((row) => [row.id, row]));
  // The skipped test never runs its body, so it emits no branch assertion and no
  // row; the test that asserts nothing emits none either.
  assert.equal(byId.size, 3, stdout);

  const reject = [...byId.values()].find(
    (row) => row.id.endsWith('fixture.test.mjs::rejects a stale attempt'),
  );
  assert.deepEqual(reject, {
    id: reject.id,
    branch: 'reject',
    outcome: 'passed',
  });

  const other = [...byId.values()].find(
    (row) => row.id.endsWith('fixture-second.test.mjs::rejects a stale attempt'),
  );
  assert.equal(other.branch, 'accept', 'identities must not collapse across files');

  assert.equal(
    [...byId.values()].some((row) => row.id.endsWith('skipped case')),
    false,
    'a skipped test cannot prove a branch',
  );
  assert.equal(
    [...byId.values()].some((row) => row.id.endsWith('asserts no branch')),
    false,
    'an unasserted test must not become a row',
  );
});

test('a failed test keeps its asserted branch, and an unmarked test is not evidence', () => {
  const rows = buildRows([
    { type: 'test:fail', data: { name: 'accepts a fresh attempt', file: '/repo/a.test.mjs', line: 3, details: { type: 'test' } } },
    { type: 'test:diagnostic', data: { file: '/repo/a.test.mjs', line: 3, message: 'SCENARIO_BRANCH: accept' } },
    { type: 'test:pass', data: { name: 'no assertion', file: '/repo/a.test.mjs', line: 9, details: { type: 'test' } } },
  ]);
  const rendered = JSON.parse(render(rows).slice('COVERAGE: '.length));
  assert.equal(rendered.tests.length, 1, 'the unmarked test emits no row');
  assert.equal(rendered.tests[0].outcome, 'failed');
  assert.equal(rendered.tests[0].branch, 'accept');
});

test('a malformed marker is ignored rather than guessed', () => {
  const rows = buildRows([
    { type: 'test:diagnostic', data: { file: '/repo/a.mjs', line: 3, message: 'SCENARIO_BRANCH: maybe' } },
    { type: 'test:pass', data: { name: 'x', file: '/repo/a.mjs', line: 3, details: { type: 'test' } } },
  ]);
  assert.equal(JSON.parse(render(rows).slice('COVERAGE: '.length)).tests.length, 0);
});
