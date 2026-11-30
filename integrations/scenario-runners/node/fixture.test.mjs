// Fixture the reporter test drives: one rejected branch, one accepted branch, a
// skipped case, and a test that asserts nothing.
import assert from 'node:assert/strict';
import test from 'node:test';

test('rejects a stale attempt', (t) => {
  t.diagnostic('SCENARIO_BRANCH: reject');
  assert.equal(1 + 1, 2);
});

test('accepts a fresh attempt', (t) => {
  t.diagnostic('SCENARIO_BRANCH: accept');
  assert.equal(1 + 1, 2);
});

test('skipped case', { skip: true }, (t) => {
  t.diagnostic('SCENARIO_BRANCH: reject');
});

test('asserts no branch', () => {
  assert.equal(1 + 1, 2);
});
