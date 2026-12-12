# Q-MBX-1: the mailbox decision test admits a backed decision

Base: 8c98260c. Scope: `tools/package/tests/test_mailbox_decisions.py` and this file. No decision is ratified here.

Contract: exactly one Q-MBX-1 row in the register. It is either `proposed` (no date, no owner row) or `accepted` /
`accepted_with_changes` / `rejected`, backed by exactly one owner-decisions.tsv row authored by the Owner, with the same
status, date, author and non-empty text. The alternative chosen is not interpreted. Q-MBX-2 and Q-MBX-3 stay `proposed`.

Why `rejected`: it is one of the three answers the Owner may give (`tools/package/generate.py` `RESOLVED`,
`decision_consistency.py` `ANSWERED`, `check.py` status list). Refusing it would make the test choose for the Owner; the
protection is the matching owner row, which `rejected` needs like any other answer.

## Evidence (external, round 1)

Persisted in `/tmp/rakka-mbx1-test.wfg3Ir` (temporary directory, may disappear):
- `red.log`: old test on a synthetic ratification (`Owner (synthetic)`, `accepted_with_changes`): 2 tests, 1 failure,
  `test_the_other_mailbox_decisions_are_not_approved`, `'proposed' != 'accepted_with_changes'` for Q-MBX-1.
- `green.log`: round 1 test (sha256 `9c9eb102…36de36`) on the same synthetic TSVs: 4 tests, OK, with `ResourceWarning`
  for unclosed files.

Not persisted there (console only, if seen at all): commands, exit codes, SHA, toolchain, any GREEN on the unratified
tree. The ratifier real run A-07 (155/156) was reported to this task; its log is not in that directory.

## Round 2

- [x] External validation: PASS (Owner terminal, on 8c98260c plus the uncommitted candidate)
- [x] Independent review: GO, no blockers (as reported by the Owner)

Evidence persisted in `~/rakka-mbx1-evidence.d88iI1/` (outside the repository):

- Reconstructed RED: 5 tests, the two expected failures (`rejected` admitted, `mismatched status`).
- GREEN: 5/5, no `ResourceWarning`.
- Package suite (`unittest discover -s tools/package/tests`): 159/159 in 40.472 s.
- `check.py`: first run failed because `upstream/pekko` was not initialized; after initializing the pinned submodule the
  retry exited 0 (`failures=0`; the known temporary debt Q-EVT-9 is still reported).
- Test file and decision TSV hashes are equal before and after the run.

The runner the Owner actually used differs from the illustrative script below (it records `EXIT`/`EXPECTED` pairs, has a
`package-check-retry` step and records no `whitespace` step); the evidence directory's `commands.txt` and
`exit-codes.txt` are what was run. The limitation below on TDD stands.

The RED of `rejected` is reconstructed by removing it from `DECIDED` in a temporary copy of the new test; it was not
observed before the change was written. The positive test lists its statuses literally, independent of `DECIDED`.

Deferred to a separate step: the external ratification package's `test_14` fixture is incompatible with this test.

## External validation

Illustrative script. Run from the worktree root:

    sed -n '/^```bash$/,/^```$/p' odd/tasks/mbx1-ratification-test.md | sed '1d;$d' | bash

```bash
set -u
cd ~/workspace/pablogore/rakka-wt-mbx1-ratify-test || exit 2
TEST=tools/package/tests/test_mailbox_decisions.py
DOC=odd/tasks/mbx1-ratification-test.md
export PYTHONDONTWRITEBYTECODE=1
OUT=$(mktemp -d "$HOME/rakka-mbx1-evidence.XXXXXX") || exit 2
run() { name=$1; shift; echo "$name: $*" >>"$OUT/commands.txt"; "$@" </dev/null >"$OUT/$name.log" 2>&1; rc=$?; echo "$name $rc" | tee -a "$OUT/exit-codes.txt"; }
{ git rev-parse HEAD; git status --porcelain; } >"$OUT/sha.txt"
shasum -a 256 "$TEST" "$DOC" docs/decisions/register.tsv docs/decisions/owner-decisions.tsv >"$OUT/hashes-before.txt"
{ command -v python3.12; python3.12 --version; git --version; uname -a; } >"$OUT/toolchain.txt" 2>&1
git diff >"$OUT/candidate.diff"; cp "$TEST" "$DOC" "$OUT/"

mkdir -p "$OUT/red/tools/package/tests" "$OUT/red/docs"; cp -R docs/decisions "$OUT/red/docs/"
sed 's/^DECIDED = .*/DECIDED = ("accepted", "accepted_with_changes")/' "$TEST" >"$OUT/red/$TEST"
run red-mutation diff "$TEST" "$OUT/red/$TEST"                 # expected 1: the mutation applied
run red python3.12 -I "$OUT/red/$TEST" -v                      # expected 1
run green python3.12 -I "$TEST" -v                             # expected 0
run package-tests python3.12 -m unittest discover -s tools/package/tests   # expected 0
run package-check python3.12 tools/package/check.py            # expected 0
run whitespace git diff --check                                # expected 0

shasum -a 256 "$TEST" "$DOC" docs/decisions/register.tsv docs/decisions/owner-decisions.tsv >"$OUT/hashes-after.txt"
git status --porcelain >"$OUT/status-after.txt"
echo "evidence: $OUT"
```

Expected RED: 5 tests, `FAILED (failures=2)`, both because of the removed status: subtest `rejected` of
`test_a_proposed_or_backed_mbx_1_is_admitted` (`unknown status`), and subtest `mismatched status` of
`test_an_unbacked_or_inconsistent_mbx_1_is_refused` (its row says `rejected`, so it stops at `unknown status`).
Expected GREEN: 5 tests, OK. Also expected: `hashes-before.txt` equals `hashes-after.txt`, and no `ResourceWarning` in `green.log`.
