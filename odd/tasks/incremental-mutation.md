# Replace the mutant catalogue with SimLab's incremental mutation testing (Owner contract, 2026-12-07)

- [x] 1. `scripts/mutate` + tests (#699, hardened in #702): 11 behavioral tests
- [x] 2. Skill `skills/incremental-mutation-testing` (#700)
- [x] 3. Real campaigns on Rakka code, bootstrap mode, on `2e1dad38`: 7 killed, 1 invalid (PASS, 127 s); real timeout stays INCOMPLETE; the survivor `config-zero-size` found on `27039e31` was closed by the test in `b31dd68e` (same mutant KILLED on `b31dd68e`)
- [x] 4. Catalogue, runners, certification and their tests removed; gates and docs updated (#701)
- [x] 5. External PR gate on `2e1dad38`: APPROVED, 371 s cold; replay 3811/3811; line coverage 98.18 %
- [x] 6. Campaign through `scripts/mutate --validated` (request flow) on `047cbb53`, after the executor reached the integration branch: incremental PASS 5/5 KILLED, 548 of 600 s (gate 409 s + campaign 139 s). The earlier extraordinary acceptance campaign (177 s) stays INCOMPLETE; 725 s accumulated. The one-off exception that kept those 177 s out of the incremental budget is consumed and not reusable (recorded in the Owner exception file of that campaign)

Still open: the 409 s gate exceeds the 300 s maximum of the PR gate. The 600 s budget is not enforced per PR by `scripts/mutate`, and there is no isolation or budget guarantee beyond what its skill lists.

## Budget closure (#708 follow-up, Owner 2026-12-09, Q-X-34)

Fix `3ca0b0a5` is already integrated (ancestor of `origin/feat/pekko-rust-pilot-migration`); nothing historical is touched and no fix is duplicated.

- [x] Q-X-34 registered: `classic-foundation.decisions.tsv` (proposed), `owner-decisions.tsv` (accepted, Owner instruction) and `owner-batch-02.md`. `decisions.md`, `register.tsv` and counters are generated: run `uv run tools/package/generate.py` externally.
- [x] Semantics (Owner option 1): a rebase or amend excludes already recorded consumption; rewriting history to recover budget is prohibited by Factory policy. Procedural restriction, not technically enforced. No persistence, branch identity or tree identity is authorized. Reflected in the `scripts/mutate` header and the SKILL.md limits.
- [x] Header comment of `scripts/mutate` rewritten (it had a broken sentence, "Both keeps its first budget").
- [ ] Characterization test `test_a_branch_whose_commits_cannot_be_listed_is_refused_before_any_run`: the `|| die` already existed, so no RED exists or is claimed; the test is written, not run in the session. Pending external run.
- [ ] RED/GREEN discrepancy (below): pending external run.

### Why the recorded RED and GREEN differ

`2c071c18` (RED, never observed at the time: "RED not yet observed") was written with `LIMIT=600`: it expected `max_seconds=300` (`600 - 200 - 100`). #711 (`8262c70e`) moved `LIMIT` to 900 before the GREEN `3ca0b0a5`, so that commit's test file expects `max_seconds=600` (`900 - 200 - 100`) and its other tests use 899/900. The RED test is the same behavior with the old constant. There is no contemporaneous RED at the final LIMIT; none is fabricated. The comparison below is retrospective.

External comparison, identical test file (that of `3ca0b0a5`) and identical `LIMIT=900`; only `scripts/mutate` differs (before the fix, `899329e6`, vs. the fix):

```sh
git worktree add --detach ../rakka-cmp 3ca0b0a5 && cd ../rakka-cmp
git show 899329e6:scripts/mutate > scripts/mutate        # without the fix
python3.12 -I -m unittest discover -s tools/gates -p test_mutate.py -k test_a_new_commit_does_not_recover_the_budget_of_the_branch -k test_an_extraordinary_budget_stays_per_candidate; echo "pre-fix exit $?"   # expected: first FAIL (max_seconds=899 vs 600: only the candidate's own records are charged), second OK
git checkout -- scripts/mutate
python3.12 -I -m unittest discover -s tools/gates -p test_mutate.py -k test_a_new_commit_does_not_recover_the_budget_of_the_branch -k test_an_extraordinary_budget_stays_per_candidate; echo "fix exit $?"        # expected: both OK
```

## External validation checkpoint (not run in the session)

On the pushed SHA of this branch, outside the agent session: `python3.12 -I -m unittest discover -s tools/gates` (includes the new test), `uv run tools/package/generate.py` then `uv run tools/package/check.py`, `uv run python -m unittest discover -s tools/package/tests`, and the two comparison runs above. Then independent review (the author does not approve): confirm Q-X-34 in the four decision files, the header text, the SKILL.md bullet, the characterization test and the comparison output.
