# Replace the mutant catalogue with SimLab's incremental mutation testing (Owner contract, 2026-12-07)

- [x] 1. `scripts/mutate` + tests (#699, hardened in #702): 11 behavioral tests
- [x] 2. Skill `skills/incremental-mutation-testing` (#700)
- [x] 3. Real campaigns on Rakka code, bootstrap mode, on `2e1dad38`: 7 killed, 1 invalid (PASS, 128 s); real timeout stays INCOMPLETE; a survivor found on `27039e31` was closed with a test
- [x] 4. Catalogue, runners, certification and their tests removed; gates and docs updated (#701)
- [x] 5. External PR gate on `2e1dad38`: APPROVED, 371 s cold; replay 3811/3811; line coverage 98.19 %
- [ ] 6. Campaign through `scripts/mutate --validated` (request flow): impossible until the executor is on the integration branch
