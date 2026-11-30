// A same-named test in another file: the identity must stay path-qualified.
import test from 'node:test';

test('rejects a stale attempt', (t) => {
  t.diagnostic('SCENARIO_BRANCH: accept');
});
