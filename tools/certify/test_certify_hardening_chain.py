"""Hardening of the resumed chain (review residual of H1): every link must carry the sha, engine identity and worktree of the resuming run and lie inside the evidence root,
and a real SIGTERM delivered through on_term must never leave a CERTIFIED verdict. Forged state.json files; stub engine: no mutant, no cargo."""
import json, os, sys, tempfile, threading, time, unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import certify as c
import test_certify_abort_policy as base


def forge(evidence, **changes):
    state = c.load(os.path.join(evidence, "state.json"))
    state.update(changes)
    c.save(os.path.join(evidence, "state.json"), state)


def chain_that_would_certify(tmp):
    first = base.stage_run(tmp, "first", [], 143)
    with open(os.path.join(first, "results.jsonl"), "w") as f:
        f.writelines(json.dumps({"name": n, "outcome": "DETECTED"}) + "\n" for n in ("a-mutant", "b-mutant"))
    return first, base.stage_run(tmp, "second", [base.step("c-mutant", "DETECTED")], 0, summary=base.SUMMARY_LINE, resumed_from=first)


class ResumedChainIdentity(unittest.TestCase):
    def test_an_honest_chain_certifies(self):
        with tempfile.TemporaryDirectory() as tmp:
            self.assertEqual(base.drive(chain_that_would_certify(tmp)[1])[3], "CERTIFIED")

    def test_a_link_with_another_sha_engine_identity_or_worktree_cannot_certify(self):
        for key, forged in (("sha", "f" * 40), ("engine_id", "another-engine"), ("worktree", "/somewhere/else")):
            with self.subTest(key=key), tempfile.TemporaryDirectory() as tmp:
                first, second = chain_that_would_certify(tmp)
                forge(first, **{key: forged})
                self.assertEqual(base.drive(second)[3], "INCONSISTENT")
                problems = json.load(open(os.path.join(second, "report.json")))["chain_problems"]
                self.assertTrue(any(key in p for p in problems), problems)

    def test_a_forged_link_deeper_in_the_chain_is_found_too(self):
        with tempfile.TemporaryDirectory() as tmp:
            first, _ = chain_that_would_certify(tmp)
            middle = base.stage_run(tmp, "middle", [], 143, resumed_from=first)
            third = base.stage_run(tmp, "third", [base.step("c-mutant", "DETECTED")], 0, summary=base.SUMMARY_LINE, resumed_from=middle)
            forge(first, sha="f" * 40)
            self.assertEqual(base.drive(third)[3], "INCONSISTENT")

    def test_a_resumed_from_outside_the_evidence_root_cannot_certify_and_its_rows_are_not_read(self):
        with tempfile.TemporaryDirectory() as tmp, tempfile.TemporaryDirectory() as elsewhere:
            first, second = chain_that_would_certify(tmp)
            outside = os.path.join(elsewhere, "ev")
            os.rename(first, outside)
            forge(second, resumed_from=outside)
            problems = []
            self.assertEqual(c.carried_rows(outside, problems=problems, root=tmp), [])
            self.assertTrue(any("evidence root" in p for p in problems), problems)
            self.assertEqual(base.drive(second)[3], "INCONSISTENT")


STUB_THAT_IGNORES_SIGTERM = "import signal; signal.signal(signal.SIGTERM, signal.SIG_IGN); open('ready', 'w').close()\n"


class RealSigtermThroughTheSupervisor(unittest.TestCase):
    def test_a_sigterm_delivered_through_on_term_never_leaves_certified(self):
        with tempfile.TemporaryDirectory() as tmp:
            steps = [base.step("a-mutant", "DETECTED"), base.step("b-mutant", "DETECTED"), base.step("c-mutant", "DETECTED", pause=1.0)]
            evidence = base.stage_run(tmp, "r", steps, 0, summary=base.SUMMARY_LINE)
            worktree = c.load(os.path.join(evidence, "state.json"))["worktree"]
            engine = os.path.join(worktree, "tools", "gates", "mutant_runner.py")
            with open(engine) as f:
                source = f.read()
            with open(engine, "w") as f:
                f.write(STUB_THAT_IGNORES_SIGTERM + source)          # the engine finishes and exits 0 although it was told to stop
            ready = os.path.join(worktree, "ready")
            old, c.POLL_SECONDS = c.POLL_SECONDS, 0.02
            try:
                supervisor = c.Supervisor(evidence)
                outcome = {}
                thread = threading.Thread(target=lambda: outcome.update(done=supervisor.stage_d()))
                thread.start()
                deadline = time.time() + 20
                while not os.path.exists(ready) and time.time() < deadline:
                    time.sleep(0.01)
                self.assertTrue(os.path.exists(ready), "the stub engine never started")
                supervisor.on_term()                                   # the real signal path: killpg(SIGTERM) of the engine group
                thread.join(30)
                self.assertFalse(thread.is_alive())
            finally:
                c.POLL_SECONDS = old
            code, aborted = outcome["done"]
            self.assertEqual((code, aborted, supervisor.cancelled), (0, False, True))
            self.assertEqual(supervisor.report("CAMPAIGN", code, aborted), "CANCELLED")


if __name__ == "__main__":
    unittest.main()
