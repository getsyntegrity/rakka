"""The unit-mutant result taxonomy: a test binary that aborts under a mutation (SIGABRT from a panic in a destructor during unwinding) prints no `test result:` line,
so the whole-binary run proves nothing by itself. The classifier is pure: it is fed process results, never runs cargo. Fixtures are excerpts of the real logs of the mutant
`panicking-user-drop-escapes-the-guard` (unit_mutant_fixtures/)."""
import os
import unittest

import check_divergence as cd

HERE = os.path.join(os.path.dirname(os.path.abspath(__file__)), "unit_mutant_fixtures")
EXPECTED = "a_stopped_actor_whose_drop_panics_terminates"
ABORTING = "stacked_behaviors_whose_drops_panic_do_not_stop_a_restart_or_a_termination"
BYSTANDER = "a_panic_payload_whose_drop_panics_is_still_decided_about"


def fixture(name):
    with open(os.path.join(HERE, name)) as fixture_file:
        return fixture_file.read()


def run(returncode, stdout="", stderr="", timed_out=False):
    return cd.ProcessResult(returncode, stdout, stderr, timed_out)


ABORTED_BINARY = run(101, fixture("abort-whole-binary.stdout"), fixture("abort-whole-binary.stderr"))
PASSES_ALONE = run(0, fixture("passes-alone.stdout"))
FAILS_ALONE = run(101, fixture("expected-fails-alone.stdout"))
ABORTS_ALONE = run(-6, fixture("other-aborts-alone.stdout"), fixture("other-aborts-alone.stderr"))
PASSING_BINARY = run(0, "test result: ok. 10 passed; 0 failed\n")


def per_test(control, mutant):
    return lambda which: {"control": control, "mutant": mutant}[which]


def every_test_passes(*names):
    return {name: PASSES_ALONE for name in names}


class WholeBinaryVerdicts(unittest.TestCase):
    def never_rerun(self, which):
        self.fail("a normal failure must not trigger the per-test mode")

    def test_the_expected_test_failing_with_a_failed_summary_is_detected_as_before(self):
        mutant = run(101, f"test {EXPECTED} ... FAILED\ntest result: FAILED. 9 passed; 1 failed\n")
        self.assertEqual(cd.classify_unit_run(EXPECTED, PASSING_BINARY, mutant, self.never_rerun)[0], cd.DETECTED)

    def test_a_failure_of_another_test_only_is_the_harness_as_before(self):
        mutant = run(101, "test other ... FAILED\ntest result: FAILED. 9 passed; 1 failed\n")
        self.assertEqual(cd.classify_unit_run(EXPECTED, PASSING_BINARY, mutant, self.never_rerun)[0], cd.HARNESS_ERROR)

    def test_a_passing_mutant_is_undetected_and_a_failing_control_is_its_own_harness_error(self):
        self.assertEqual(cd.classify_unit_run(EXPECTED, PASSING_BINARY, PASSING_BINARY, self.never_rerun)[0], cd.UNDETECTED)
        outcome, detail = cd.classify_unit_run(EXPECTED, run(101, "test result: FAILED"), ABORTED_BINARY, self.never_rerun)
        self.assertEqual(outcome, cd.HARNESS_ERROR)
        self.assertIn("unmutated tree", detail)

    def test_a_timeout_stays_a_timeout(self):
        self.assertEqual(cd.classify_unit_run(EXPECTED, PASSING_BINARY, run(None, timed_out=True), self.never_rerun)[0], cd.TIMEOUT)

    def test_a_compile_error_or_a_failure_without_a_signal_is_not_an_abnormal_termination(self):
        compile_error = run(101, '{"reason":"compiler-message","message":{"level":"error","rendered":"error[E0425]"}}\n', "error: could not compile\n")
        self.assertEqual(cd.classify_unit_run(EXPECTED, PASSING_BINARY, compile_error, self.never_rerun)[0], cd.BUILD_ERROR)
        infrastructure = run(101, "", "error: no matching package named `bytes` found\n")
        self.assertEqual(cd.classify_unit_run(EXPECTED, PASSING_BINARY, infrastructure, self.never_rerun)[0], cd.HARNESS_ERROR)

    def test_a_binary_killed_by_a_signal_is_abnormal_wherever_the_signal_is_reported(self):
        self.assertTrue(cd.terminated_by_signal(ABORTED_BINARY))
        self.assertTrue(cd.terminated_by_signal(run(-6)))
        self.assertFalse(cd.terminated_by_signal(run(101, "", "error: could not compile")))


class AbnormalTerminationPerTest(unittest.TestCase):
    ALL = (EXPECTED, ABORTING, BYSTANDER)

    def classify(self, control_tests, mutant_tests):
        return cd.classify_unit_run(EXPECTED, PASSING_BINARY, ABORTED_BINARY, per_test(control_tests, mutant_tests))

    def test_the_expected_test_failing_alone_while_another_test_aborts_is_detected_when_the_control_passes_every_test(self):
        mutant_tests = {EXPECTED: FAILS_ALONE, ABORTING: ABORTS_ALONE, BYSTANDER: PASSES_ALONE}
        outcome, detail = self.classify(every_test_passes(*self.ALL), mutant_tests)
        self.assertEqual(outcome, cd.DETECTED)
        self.assertIn("abnormal termination", detail)

    def test_the_expected_test_aborting_alone_is_detected_when_the_control_passes_it(self):
        mutant_tests = {EXPECTED: ABORTS_ALONE, ABORTING: PASSES_ALONE, BYSTANDER: PASSES_ALONE}
        self.assertEqual(self.classify(every_test_passes(*self.ALL), mutant_tests)[0], cd.DETECTED)

    def test_an_abort_in_an_unexpected_test_while_the_expected_one_passes_is_indeterminate_never_detected(self):
        mutant_tests = {EXPECTED: PASSES_ALONE, ABORTING: ABORTS_ALONE, BYSTANDER: PASSES_ALONE}
        self.assertEqual(self.classify(every_test_passes(*self.ALL), mutant_tests)[0], cd.INDETERMINATE)

    def test_an_abort_in_every_test_is_indeterminate(self):
        mutant_tests = {name: ABORTS_ALONE for name in self.ALL}
        self.assertEqual(self.classify(every_test_passes(*self.ALL), mutant_tests)[0], cd.INDETERMINATE)

    def test_a_control_that_fails_or_aborts_a_test_alone_is_a_harness_error_with_its_own_message(self):
        for broken in (FAILS_ALONE, ABORTS_ALONE):
            outcome, detail = self.classify({**every_test_passes(*self.ALL), BYSTANDER: broken}, {EXPECTED: FAILS_ALONE})
            self.assertEqual(outcome, cd.HARNESS_ERROR)
            self.assertIn("control", detail)
            self.assertNotIn("unmutated tree", detail)

    def test_an_empty_test_list_or_a_filter_that_matches_nothing_never_passes_vacuously(self):
        self.assertEqual(self.classify({}, {})[0], cd.HARNESS_ERROR)
        vacuous = run(0, "running 0 tests\n\ntest result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 9 filtered out\n")
        self.assertEqual(self.classify({**every_test_passes(*self.ALL), BYSTANDER: vacuous}, {EXPECTED: FAILS_ALONE})[0], cd.HARNESS_ERROR)
        self.assertNotEqual(self.classify(every_test_passes(*self.ALL), {EXPECTED: vacuous})[0], cd.DETECTED)

    def test_a_missing_expected_test_is_a_harness_error(self):
        self.assertEqual(self.classify(every_test_passes(BYSTANDER), {BYSTANDER: PASSES_ALONE})[0], cd.HARNESS_ERROR)

    def test_a_timeout_while_running_one_test_is_a_timeout(self):
        hung = run(None, timed_out=True)
        self.assertEqual(self.classify(every_test_passes(*self.ALL), {EXPECTED: hung, ABORTING: ABORTS_ALONE})[0], cd.TIMEOUT)


class OnlyASignalIsAnAbort(unittest.TestCase):
    ALL = (EXPECTED, ABORTING, BYSTANDER)
    EXITS_WITHOUT_SIGNAL = run(1, "running 1 test\n", "error: something else ended the process\n")
    IGNORED = run(0, "running 1 test\ntest x ... ignored\n\ntest result: ok. 0 passed; 0 failed; 1 ignored; 0 measured; 9 filtered out\n")

    def classify(self, expected_alone):
        mutant_tests = {EXPECTED: expected_alone, ABORTING: ABORTS_ALONE, BYSTANDER: PASSES_ALONE}
        return cd.classify_unit_run(EXPECTED, PASSING_BINARY, ABORTED_BINARY, per_test(every_test_passes(*self.ALL), mutant_tests))

    def test_an_exit_without_a_signal_or_an_ignored_expected_test_is_never_a_detection(self):
        for other in (self.EXITS_WITHOUT_SIGNAL, self.IGNORED):
            self.assertEqual(cd.single_test_outcome(other), "other")
            self.assertEqual(self.classify(other)[0], cd.INDETERMINATE)

    def test_only_a_signal_makes_a_single_test_run_aborted(self):
        self.assertEqual(cd.single_test_outcome(ABORTS_ALONE), "aborted")
        self.assertEqual(cd.single_test_outcome(run(1, "running 1 test\n")), "other")

    def test_a_control_test_that_exits_without_a_signal_or_is_ignored_is_a_harness_error(self):
        for other in (self.EXITS_WITHOUT_SIGNAL, self.IGNORED):
            outcome, _ = cd.classify_unit_run(EXPECTED, PASSING_BINARY, ABORTED_BINARY, per_test({**every_test_passes(*self.ALL), BYSTANDER: other}, {EXPECTED: FAILS_ALONE}))
            self.assertEqual(outcome, cd.HARNESS_ERROR)


class LibModuleExpectedName(unittest.TestCase):
    """A lib-module mutant names its expected test bare, while `--list` reports the full path `module::tests::name`."""
    BARE = "the_count_wraps"
    FULL = "actor::supervision::tests::the_count_wraps"

    def classify(self, names, mutant_tests):
        return cd.classify_per_test(self.BARE, every_test_passes(*names), mutant_tests)

    def test_a_bare_expected_name_matches_the_one_listed_test_ending_in_it(self):
        self.assertEqual(self.classify((self.FULL, "actor::supervision::tests::other"), {self.FULL: FAILS_ALONE, "actor::supervision::tests::other": ABORTS_ALONE})[0], cd.DETECTED)

    def test_an_ambiguous_or_absent_bare_name_is_a_harness_error_never_a_detection(self):
        ambiguous = (self.FULL, "actor::other::tests::the_count_wraps")
        self.assertEqual(self.classify(ambiguous, {name: FAILS_ALONE for name in ambiguous})[0], cd.HARNESS_ERROR)
        self.assertEqual(self.classify(("actor::supervision::tests::unrelated",), {"actor::supervision::tests::unrelated": FAILS_ALONE})[0], cd.HARNESS_ERROR)


class OutcomeEnumeration(unittest.TestCase):
    def test_an_indeterminate_mutant_is_an_error_exit_never_a_detection(self):
        counts = {cd.UNDETECTED: 0, cd.PATCH_ERROR: 0, cd.BUILD_ERROR: 0, cd.HARNESS_ERROR: 0, cd.TIMEOUT: 0, cd.INDETERMINATE: 1}
        self.assertEqual(cd.final_exit_code(counts, {2821}, True, 2821, False), 2)

    def test_the_test_binary_is_found_in_the_cargo_json_artifacts(self):
        artifact = '{"reason":"compiler-artifact","target":{"name":"classic_panicking_drop","kind":["test"]},"profile":{"test":true},"executable":"/t/classic_panicking_drop-1"}\n'
        other = '{"reason":"compiler-artifact","target":{"name":"rakka_actor","kind":["lib"]},"profile":{"test":false},"executable":null}\n'
        self.assertEqual(cd.test_binary(run(0, other + artifact), "test:classic_panicking_drop"), "/t/classic_panicking_drop-1")
        self.assertIsNone(cd.test_binary(run(0, other), "test:classic_panicking_drop"))

    def test_the_tests_are_read_from_the_list_output(self):
        self.assertEqual(cd.listed_tests(run(0, "a: test\nb::c: test\nsome: bench\n\n2 tests, 0 benchmarks\n")), ["a", "b::c"])


if __name__ == "__main__":
    unittest.main()
