# Replace the mutant catalogue with SimLab's incremental mutation testing (Owner contract, 2026-12-07)

- [x] 1. `scripts/mutate` + tests (#699, hardened in #702): 11 behavioral tests
- [x] 2. Skill `skills/incremental-mutation-testing` (#700)
- [x] 3. Real campaigns on Rakka code, bootstrap mode, on `2e1dad38`: 7 killed, 1 invalid (PASS, 127 s); real timeout stays INCOMPLETE; the survivor `config-zero-size` found on `27039e31` was closed by the test in `b31dd68e` (same mutant KILLED on `b31dd68e`)
- [x] 4. Catalogue, runners, certification and their tests removed; gates and docs updated (#701)
- [x] 5. External PR gate on `2e1dad38`: APPROVED, 371 s cold; replay 3811/3811; line coverage 98.18 %
- [x] 6. Campaign through `scripts/mutate --validated` (request flow) on `047cbb53`, after the executor reached the integration branch: incremental PASS 5/5 KILLED, 548 of 600 s (gate 409 s + campaign 139 s). The earlier extraordinary acceptance campaign (177 s) stays INCOMPLETE; 725 s accumulated. The one-off exception that kept those 177 s out of the incremental budget is consumed and not reusable (recorded in the Owner exception file of that campaign)

Still open: the 409 s gate exceeds the 300 s maximum of the PR gate. The 600 s budget is not enforced per PR by `scripts/mutate`, and there is no isolation or budget guarantee beyond what its skill lists.
