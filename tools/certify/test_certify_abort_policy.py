"""Abort policy and fail-closed verdict of the certification supervisor (F1): only PROVEN infrastructure aborts a campaign; every other error is recorded per mutant and the
campaign continues; a campaign with any unresolved result never obtains CERTIFIED; the campaign resumes from its persistent per-mutant record. Stub engine: no mutant, no cargo."""
import json, os, sys, tempfile, textwrap, unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import certify as c
import certify_logic as logic

# Minimal excerpt of the aborting row of campaign 715c0990 (panicking-user-drop-escapes-the-guard): the mutant itself aborted the test binary.
ABORTING_ROW_OF_715C0990 = {"name": "panicking-user-drop-escapes-the-guard", "outcome": "HARNESS_ERROR", "family": "actor",
                            "line": "panic in a destructor during cleanup\nthread caused non-unwinding panic. aborting.\nerror: test failed, to rerun pass `--test classic_panicking_drop`\n"}
BUILD_SIGNATURE = "error: couldn't read `/var/T/pekko-mutants-1-x/m/rakka-actor/../../cases/oracle-ids/event-bus.txt`: No such file or directory (os error 2)"
PROVEN_INFRASTRUCTURE = [
    ("BUILD_ERROR", BUILD_SIGNATURE),
    ("BUILD_ERROR", "error: failed to load manifest for workspace member `/x/crates/rakka-actor`"),
    ("BUILD_ERROR", "error: the lock file /x/Cargo.lock needs to be updated but --locked was passed"),
    ("HARNESS_ERROR", BUILD_SIGNATURE),                                      # cargo failed without a compiler error and could not read a file
    ("HARNESS_ERROR", "the authoritative Cargo.lock is missing: no mutant is built without it"),
    ("HARNESS_ERROR", "the cases directory is missing: the crate includes files from it, no mutant is built without it"),
    ("HARNESS_ERROR", "the unit tests fail on the unmutated tree"),
    ("HARNESS_ERROR", "the control does not pass every test alone: some_test"),
    ("HARNESS_ERROR", "no test of the control binary could be listed to run alone"),
]
UNRESOLVED = ("HARNESS_ERROR", "BUILD_ERROR", "PATCH_ERROR", "TIMEOUT", "INDETERMINATE", "UNDETECTED", "SOMETHING_NEW")
CLEAN_SUMMARY = {"detected": 3, "total": 3, "undetected": 0, "errors": 0, "pending": 0, "control": "CLEAN"}
NAMES = {"a-mutant", "b-mutant", "c-mutant"}
SUMMARY_LINE = "MUTANTS fresh-detected 3/3  undetected 0  errors 0  pending 0  control CLEAN"


def rows_of(**outcomes):
    return [{"name": n.replace("_", "-"), "outcome": o} for n, o in outcomes.items()]


def all_detected():
    return rows_of(a_mutant="DETECTED", b_mutant="DETECTED", c_mutant="DETECTED")


def verdict(rows, summary=CLEAN_SUMMARY, code=0, end="CAMPAIGN", registered=NAMES, smoke_ok=True):
    return logic.final_verdict(end, code, summary, rows, registered, smoke_ok)


class ProvenInfrastructure(unittest.TestCase):
    def test_every_proven_infrastructure_signature_aborts(self):
        for outcome, line in PROVEN_INFRASTRUCTURE:
            with self.subTest(outcome=outcome, line=line[:50]):
                self.assertTrue(logic.is_infrastructure(outcome, line))

    def test_the_aborting_harness_error_of_715c0990_is_not_infrastructure(self):
        self.assertFalse(logic.is_infrastructure(ABORTING_ROW_OF_715C0990["outcome"], ABORTING_ROW_OF_715C0990["line"]))

    def test_mutant_attributable_errors_never_abort(self):
        for outcome, line in [("HARNESS_ERROR", "failed, but not the expected test: x"), ("HARNESS_ERROR", "the expected test t is not (exactly once) among the tests of the binary"),
                              ("HARNESS_ERROR", "Ran 0 tests SyntaxError"), ("HARNESS_ERROR", ""), ("HARNESS_ERROR", None), ("BUILD_ERROR", "error[E0425]: cannot find value `x`"),
                              ("TIMEOUT", BUILD_SIGNATURE), ("INDETERMINATE", BUILD_SIGNATURE), ("PATCH_ERROR", BUILD_SIGNATURE), ("DETECTED", BUILD_SIGNATURE), ("UNDETECTED", BUILD_SIGNATURE)]:
            with self.subTest(outcome=outcome, line=line):
                self.assertFalse(logic.is_infrastructure(outcome, line))


STUB_ENGINE = textwrap.dedent('''
    import json, os, sys, time
    d = os.path.join(".gates", "mutants", "runs", "r1"); os.makedirs(d)
    plan = json.load(open(os.path.join(os.path.dirname(os.path.abspath(".")), "plan.json")))
    for step in plan["steps"]:
        json.dump({"mutants": {step["name"]: [step["outcome"], None, None, step["line"]]}}, open(os.path.join(d, step["name"] + ".json"), "w"))
        time.sleep(step.get("pause", 0))
    print(plan.get("summary", ""))
    sys.exit(plan["exit"])
''')


def stage_run(tmp, label, steps, exit_code, summary="", registry=None, resumed_from=None):
    """A supervisor run directory (evidence) and worktree whose engine is a stub that writes the planned mutant results."""
    wt, evidence = os.path.join(tmp, label, "wt"), os.path.join(tmp, label, "ev")
    os.makedirs(os.path.join(wt, "tools", "gates"))
    os.makedirs(os.path.join(evidence, "preserved"))
    open(os.path.join(wt, "tools", "gates", "mutant_runner.py"), "w").write(STUB_ENGINE)
    json.dump({"steps": steps, "exit": exit_code, "summary": summary}, open(os.path.join(tmp, label, "plan.json"), "w"))
    registry = registry or {n: f"crates/rakka-actor/src/x/{n}.rs" for n in sorted(NAMES)}
    c.save(os.path.join(evidence, "registry.json"), registry)
    write_engine_catalog(wt, registry)
    c.save(os.path.join(evidence, "state.json"), {"worktree": wt, "sha": "s" * 40, "pekko": "p", "engine_id": "e", "rustc": "r", "total": 3, "stages": {"C": "passed"}, "resumed_from": resumed_from,
                                                  "registry_sha256": logic.sha256_file(os.path.join(evidence, "registry.json"))})
    share_worktree(resumed_from, wt)
    return evidence


def share_worktree(evidence, worktree, seen=None):
    """A resumed chain belongs to one worktree (resume_compatible): give every earlier link of the chain the worktree of the run that resumes it."""
    seen = seen if seen is not None else set()
    state = c.load(os.path.join(evidence, "state.json")) if evidence and evidence not in seen else None
    if state is not None:
        seen.add(evidence)
        state["worktree"] = worktree
        c.save(os.path.join(evidence, "state.json"), state)
        share_worktree(state.get("resumed_from"), worktree, seen)


def write_engine_catalog(worktree, ids):
    """The engine's own mutant list as the supervisor reads it (MUTANTS, TOOL_MUTANTS, UNIT_MUTANTS of the parity engine module): a stub module with the given ids."""
    os.makedirs(os.path.join(worktree, "tools", "parity"), exist_ok=True)
    with open(os.path.join(worktree, "tools", "parity", "check_divergence.py"), "w") as f:
        f.write(f"MUTANTS = {{name: ('src/x/' + name + '.rs',) for name in {sorted(ids)!r}}}\nTOOL_MUTANTS = {{}}\nUNIT_MUTANTS = []\n")


def drive(evidence):
    """stage_d + report exactly as Supervisor.main does."""
    old, old_root = c.POLL_SECONDS, c.EVIDENCE_ROOT
    c.POLL_SECONDS = 0.02
    c.EVIDENCE_ROOT = os.path.dirname(os.path.dirname(evidence))     # every run of a test lives under its temporary directory: that is the evidence root
    try:
        s = c.Supervisor(evidence)
        code, aborted = s.stage_d()
        end_reason = "ABORTED_INFRASTRUCTURE" if aborted else "CAMPAIGN"
        return s, code, aborted, s.report(end_reason, code, aborted)
    finally:
        c.POLL_SECONDS, c.EVIDENCE_ROOT = old, old_root


def step(name, outcome, line="", pause=0):
    return {"name": name, "outcome": outcome, "line": line, "pause": pause}


class AbortPolicyInTheSupervisor(unittest.TestCase):
    def test_the_715c0990_harness_error_is_recorded_and_the_campaign_continues(self):
        with tempfile.TemporaryDirectory() as tmp:
            steps = [step("a-mutant", "DETECTED"), step(ABORTING_ROW_OF_715C0990["name"], "HARNESS_ERROR", ABORTING_ROW_OF_715C0990["line"], pause=0.4), step("c-mutant", "DETECTED")]
            registry = {"a-mutant": "crates/rakka-actor/src/x/a.rs", ABORTING_ROW_OF_715C0990["name"]: "crates/rakka-actor/src/actor/y.rs", "c-mutant": "crates/rakka-actor/src/x/c.rs"}
            s, code, aborted, result = drive(stage_run(tmp, "r", steps, 1, registry=registry))
            self.assertFalse(aborted)
            self.assertEqual([r["outcome"] for r in s.rows], ["DETECTED", "HARNESS_ERROR", "DETECTED"])
            self.assertEqual(result, "FAIL")

    def test_a_proven_infrastructure_failure_still_aborts_before_the_rest_runs(self):
        with tempfile.TemporaryDirectory() as tmp:
            steps = [step("a-mutant", "BUILD_ERROR", BUILD_SIGNATURE, pause=5), step("c-mutant", "DETECTED")]
            s, code, aborted, result = drive(stage_run(tmp, "r", steps, 0))
            self.assertTrue(aborted)
            self.assertEqual(result, "ABORTED_INFRASTRUCTURE")
            self.assertEqual(len(s.rows), 1)


class FailClosedVerdict(unittest.TestCase):
    def test_everything_detected_with_a_clean_summary_is_certified(self):
        self.assertEqual(verdict(all_detected()), "CERTIFIED")

    def test_any_unresolved_row_prevents_certification_even_when_the_summary_claims_zero_errors(self):
        for outcome in UNRESOLVED:
            rows = rows_of(a_mutant="DETECTED", b_mutant=outcome, c_mutant="DETECTED")
            with self.subTest(outcome=outcome):
                self.assertEqual(verdict(rows), "INCONSISTENT")              # the engine said PASS with a clean summary and the row says otherwise
                self.assertEqual(verdict(rows, code=1), "FAIL")              # the engine's own verdict
                self.assertEqual(verdict(rows, summary={**CLEAN_SUMMARY, "errors": 1}, code=1), "FAIL")

    def test_a_missing_result_prevents_certification(self):
        self.assertEqual(verdict(all_detected()[:2]), "INCONSISTENT")
        self.assertEqual(verdict([]), "INCONSISTENT")

    def test_a_result_of_a_mutant_that_is_not_registered_is_inconsistent(self):
        self.assertEqual(verdict(all_detected() + rows_of(zz_mutant="DETECTED")), "INCONSISTENT")

    def test_summary_and_rows_that_disagree_are_inconsistent(self):
        self.assertEqual(verdict(all_detected(), summary={**CLEAN_SUMMARY, "errors": 1}), "INCONSISTENT")
        self.assertEqual(verdict(all_detected(), summary={**CLEAN_SUMMARY, "detected": 2}), "INCONSISTENT")
        self.assertEqual(verdict(all_detected(), summary={**CLEAN_SUMMARY, "control": "FAILED"}), "INCONSISTENT")
        self.assertEqual(verdict(all_detected(), summary=None), "INCONSISTENT")

    def test_a_campaign_without_a_passed_smoke_is_never_certified(self):
        for smoke in (False, None):                                      # failed, or no smoke result at all
            self.assertEqual(verdict(all_detected(), smoke_ok=smoke), "INCONSISTENT")

    def test_catalog_rows_and_summary_must_correspond_exactly(self):
        detected = all_detected()
        cases = {"missing row": detected[:2], "extra row": detected + rows_of(zz_mutant="DETECTED"), "duplicate row": detected + detected[:1],
                 "duplicate replacing a row": detected[:2] + detected[:1]}
        for label, rows in cases.items():
            with self.subTest(label):
                self.assertEqual(verdict(rows), "INCONSISTENT")
        for field, value in (("detected", 2), ("total", 4), ("undetected", 1), ("errors", 1), ("pending", 1)):
            with self.subTest(field):
                self.assertEqual(verdict(detected, summary={**CLEAN_SUMMARY, field: value}), "INCONSISTENT")

    def test_verdict_strings_and_exit_codes_for_each_state(self):
        for code, text in {0: "CERTIFIED", 1: "FAIL", 2: "ERROR", 3: "INCOMPLETE", 143: "CANCELLED", -15: "CANCELLED", 99: "ERROR"}.items():
            self.assertEqual(verdict(all_detected(), code=code), text)
        for end in ("PREFLIGHT_FAILED", "ENGINE_VALIDATION_FAILED", "SMOKE_FAILED", "ABORTED_INFRASTRUCTURE", "CANCELLED_BEFORE_CAMPAIGN"):
            self.assertEqual(verdict(all_detected(), end=end), end)
        self.assertEqual(logic.verdict_exit_code("CERTIFIED"), 0)
        for state in ("INCONSISTENT", "FAIL", "ERROR", "INCOMPLETE", "CANCELLED", "ABORTED_INFRASTRUCTURE", "SMOKE_FAILED", "SOMETHING_NEW"):
            self.assertEqual(logic.verdict_exit_code(state), 1)


class SmokeInTheReport(unittest.TestCase):
    def report_of(self, stages):
        with tempfile.TemporaryDirectory() as tmp:
            evidence = stage_run(tmp, "r", [step("a-mutant", "DETECTED"), step("b-mutant", "DETECTED"), step("c-mutant", "DETECTED")], 0, summary=SUMMARY_LINE)
            state = c.load(os.path.join(evidence, "state.json"))
            state["stages"] = stages
            c.save(os.path.join(evidence, "state.json"), state)
            result = drive(evidence)[3]
            return result, json.load(open(os.path.join(evidence, "report.json"))), open(os.path.join(evidence, "report.md")).read()

    def test_the_real_smoke_outcome_decides_the_verdict_and_is_shown_in_the_report(self):
        self.assertEqual(self.report_of({"C": "passed"})[0], "CERTIFIED")
        for stages in ({}, {"C": "failed"}):
            result, data, markdown = self.report_of(stages)
            self.assertEqual((result, data["smoke_ok"]), ("INCONSISTENT", False))
            self.assertIn("Smoke passed: False", markdown)


class InterruptionAndResume(unittest.TestCase):
    def interrupted_first_run(self, tmp):
        first = stage_run(tmp, "first", [step("a-mutant", "DETECTED"), step("b-mutant", "TIMEOUT", "cargo test")], 143)
        drive(first)                                   # the engine is killed after two mutants (exit 143)
        return first

    def test_results_are_on_disk_after_each_mutant_and_survive_the_kill(self):
        with tempfile.TemporaryDirectory() as tmp:
            first = self.interrupted_first_run(tmp)
            recorded = [json.loads(line) for line in open(os.path.join(first, "results.jsonl"))]
            self.assertEqual([(r["name"], r["outcome"]) for r in recorded], [("a-mutant", "DETECTED"), ("b-mutant", "TIMEOUT")])

    def test_resume_keeps_finished_mutants_and_recorded_errors_and_is_never_certified(self):
        with tempfile.TemporaryDirectory() as tmp:
            first = self.interrupted_first_run(tmp)
            second = stage_run(tmp, "second", [step("c-mutant", "DETECTED")], 0, summary=SUMMARY_LINE, resumed_from=first)
            s, code, aborted, result = drive(second)
            self.assertEqual([r["name"] for r in s.rows], ["c-mutant"])                       # a and b were not redone
            report = json.load(open(os.path.join(second, "report.json")))
            self.assertEqual(result, "INCONSISTENT")                                         # the recorded TIMEOUT of b is still unresolved
            self.assertIn("b-mutant", [r["name"] for r in report["errors"]])

    def test_a_rerun_of_an_errored_mutant_supersedes_its_recorded_error(self):
        with tempfile.TemporaryDirectory() as tmp:
            first = self.interrupted_first_run(tmp)
            second = stage_run(tmp, "second", [step("b-mutant", "DETECTED"), step("c-mutant", "DETECTED")], 0, summary=SUMMARY_LINE, resumed_from=first)
            self.assertEqual(drive(second)[3], "CERTIFIED")

    def test_resume_follows_a_chain_of_interrupted_runs(self):
        with tempfile.TemporaryDirectory() as tmp:
            first = self.interrupted_first_run(tmp)
            second = stage_run(tmp, "second", [step("c-mutant", "TIMEOUT")], 143, resumed_from=first)
            drive(second)
            third = stage_run(tmp, "third", [], 0, summary=SUMMARY_LINE, resumed_from=second)
            self.assertEqual(drive(third)[3], "INCONSISTENT")
            self.assertEqual(sorted(r["name"] for r in json.load(open(os.path.join(third, "report.json")))["errors"]), ["b-mutant", "c-mutant"])


class PostMergeLogHome(unittest.TestCase):
    PROBE = "import importlib.util,sys;s=importlib.util.spec_from_file_location('post_merge',sys.argv[1]);m=importlib.util.module_from_spec(s);s.loader.exec_module(m);print(m.LOG_ROOT)"

    def log_root(self, home):
        import subprocess
        here = os.path.dirname(os.path.abspath(__file__))
        env = {k: v for k, v in os.environ.items() if k != "RAKKA_CERTIFICATION_HOME"}
        env.update({"RAKKA_CERTIFICATION_HOME": home} if home else {})
        done = subprocess.run(["python3.12", "-B", "-c", self.PROBE, os.path.join(here, "post_merge.py")], capture_output=True, text=True, env=env, cwd=here)
        return done.stdout.strip(), here

    def test_post_merge_logs_follow_the_certification_home_and_default_to_the_script_directory(self):
        self.assertEqual(self.log_root("/somewhere")[0], "/somewhere/post-merge")
        root, here = self.log_root(None)
        self.assertEqual(root, os.path.join(here, "post-merge"))


if __name__ == "__main__":
    unittest.main()
