-- Comparison identity for one recorded eval run (#878).
--
-- A pass rate means nothing on its own: two runs are comparable only when the
-- declared inputs that produced them agree — the grader bytes, the fixture
-- contract, the executor and its isolation policy, the declared model, the
-- harness version and the trial/lift protocol. Before this migration the
-- history kept the score and dropped the conditions, so "0.90 then 0.85" could
-- not be told apart from an executor swap.
--
-- The columns are additive and nullable on purpose: every row recorded before
-- this migration keeps its score and reports a missing identity, which the
-- comparison treats as evidence it cannot use rather than as an equal input
-- set. Nothing here is a raw command, an environment value or a token: the
-- executor is stored as the hash the report already carries, credentials as
-- names, and the model as a declared label.
ALTER TABLE skill_eval_runs ADD COLUMN identity_version INTEGER;
ALTER TABLE skill_eval_runs ADD COLUMN identity_digest TEXT;
ALTER TABLE skill_eval_runs ADD COLUMN identity_json TEXT;
-- What was graded, as opposed to how: the skill's own guidance content. A
-- skill edit changes this and leaves the comparison identity intact, which is
-- exactly the change a comparison is supposed to measure.
ALTER TABLE skill_eval_runs ADD COLUMN subject_digest TEXT;
