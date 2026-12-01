#!/usr/bin/env python3
"""Writes cases/scenario-restart-closures.jsonl: creation made again (AC-SUP-011) and what a restart that waits for its children
defers or handles at once (AC-CELL-013.2, AC-CELL-007.2).

A decider entry `"resume|restart"` answers in turns (same in Scenario.java and scenario.rs). Every case is a single causal
chain; the events of two actors are never ordered against each other.
"""
import json, os, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from make_scenarios_3a import S, C, EV, NOW, TELL, DO, STOPC, WATCH  # noqa: E402
from make_scenarios_constructor import ERRORS, KIDS, child, decides, parent, FAILED  # noqa: E402

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
RELEASE = {"op": "release"}
OPEN = {"op": "open-hold", "hold": "H"}
QUIET = lambda target, count: {"op": "await-quiet", "target": target, "count": count, "ms": 300}


def failed_child_pending(directive, errors):
    """`p`'s constructor makes `k`, whose `preStart` fails, and then fails itself: `k`'s `Failed` waits in `p` while `p` is
    made again, and is forgotten with the old `k` (`p`'s decider is never asked)."""
    return [ERRORS, *parent(child(throw_in_prestart="once"), g_supervisor=decides(directive, hold="H"), constructor_fails=[1],
                            supervisor={"log-decisions": True}),
            EV("k", 1), QUIET("k", 1), OPEN, EV("p", 3), EV("k", 2), TELL("k", "after"), EV("k", 3), KIDS, EV("errs", errors),
            QUIET("errs", errors), NOW("p"), NOW("errs")]


# SupervisorHierarchySpec.scala:863-914: five failures answered alternately, six attempts, one `preStart`, no `postRestart`
FIVE = [ERRORS, *parent(child(), g_supervisor={"decider": {FAILED.format("ctor"): "resume|restart|resume|restart|resume"}},
                        constructor_fails=[1, 2, 3, 4, 5]),
        EV("p", 7), EV("k", 11), TELL("p", "after"), EV("p", 8), EV("errs", 7), QUIET("errs", 7), KIDS, NOW("p"), NOW("errs")]

# the creation made again forgets the failure: when the new instance escalates, `k` is the perpetrator and is resumed with it
THEN_ESCALATE = [*S("g", supervisor={"decider": {FAILED.format("ctor"): "resume", "boom": "resume"}, "log-decisions": True}),
                 C("g", "p", "p", log_constructor=True, spawn_in_constructor=[child(throw_on="boom")], constructor_fails=[1],
                   supervisor={"decider": {"boom": "escalate"}}),
                 EV("p", 3), EV("k", 3), TELL("k", "boom"), EV("g", 3), TELL("k", "after"), EV("k", 5), NOW("k"), NOW("p")]

# `k` waits for its blocked child when `p` fails and is resumed: `Suspend` and `Resume` wait too, and run in that order
RESUME_MID_RESTART = [
    *S("g", supervisor={"decider": {"p-boom": "resume"}, "log-decisions": True}), C("g", "p", "p", throw_on="p-boom",
                                                                                supervisor={"decider": {"k-boom": "restart"}}),
    C("p", "k", "k", throw_on="k-boom"), C("k", "gc", "gc", "gate"), TELL("gc", "block"), EV("gc", 2), TELL("k", "k-boom"), EV("k", 4),
    TELL("p", "p-boom"), EV("g", 2), TELL("p", "alive"), EV("p", 3), RELEASE, EV("k", 6), TELL("k", "after"), EV("k", 7), NOW("k"),
    NOW("gc")]

# the child `p` waits for fails while dying: its `Failed` waits for the restart and the new instance does not know the child
DYING_CHILD_FAILS = [
    *S("g", supervisor={"decider": {"boom": "restart"}}), C("g", "p", "p", throw_on="boom", supervisor={"log-decisions": True,
                                                                                                    "decider": {"block": "resume"}}),
    C("p", "gc", "gc", "gate", throw_after_gate=True), TELL("gc", "block"), EV("gc", 2), TELL("p", "boom"), EV("p", 4),
    RELEASE, EV("p", 6), TELL("p", "alive"), EV("p", 7), NOW("p"), NOW("gc"), DO("p", "children")]

# `Terminate` does not wait: an actor stopped during its restart gets no `postRestart` and tells whoever watched it meanwhile.
# This does not show whether `Watch` waits: `Terminate` lowers the state, so a deferred `Watch` would come back at once
WATCH_MID_RESTART = [
    *S("g"), C("g", "p", "p", throw_on="boom"), C("p", "c", "c", "gate"), *S("w"), TELL("c", "block"), EV("c", 2), TELL("p", "boom"),
    EV("p", 4), WATCH("w", "p"), STOPC("g", "p"), QUIET("p", 4), RELEASE, EV("w", 2), NOW("w"), NOW("p")]

# `Supervise` does not wait: `preRestart` makes `x` and the default stops it, so `p` hears of `x`, waiting, before `x`'s death
# notification. A deferred `Supervise` would come back after it and be reported as from an unregistered child. The second
# failure's `Error` is the barrier: it is published after anything the first restart reported
SUPERVISE_MID_RESTART = [
    ERRORS, *S("g"), C("g", "p", "p", throw_on="boom", spawn_in_pre_restart=[child("x")]), TELL("p", "boom"), EV("p", 6),
    {"op": "await-life", "count": 8, "before": [["x:post-stop", "p:post-restart"]]}, TELL("p", "boom"), EV("p", 11), EV("errs", 2),
    QUIET("errs", 2), NOW("x"), NOW("p"), NOW("errs")]

# SupervisorSpec.scala:421-460 "attempt restart when exception during restart": the first instance's `preRestart` throws, the
# second instance's constructor throws and the third works. Restart for any `Exception`, at most 3 times
CTOR_AND_HOOK_FAIL = [
    {"op": "subscribe", "channel": "errors", "prefix": "", "payload": True, "as": "er"},
    *S("p", supervisor={"max": 3, "match": [["java.lang.Exception", "restart"]], "log-decisions": True, "log-payload": True}),
    C("p", "c", "c", throw_on="boom", pre_restart_throws="Don't wanna!", constructor_fails=[2], log_generation=True), EV("c", 1),
    TELL("c", "boom"), TELL("c", "next"), EV("c", 6), QUIET("c", 6), EV("er", 3), QUIET("er", 3), NOW("c"), NOW("p"), NOW("er")]

CASES = {
    "rc-ctor-and-hook-fail": CTOR_AND_HOOK_FAIL,
    # a `Restart` also publishes the supervisor's own `Error`
    "rc-resume-child-failed": failed_child_pending("resume", 1),
    "rc-restart-child-fail": failed_child_pending("restart", 2),
    "rc-create-five-times": FIVE,
    "rc-create-then-escalate": THEN_ESCALATE,
    "rc-resume-mid-restart": RESUME_MID_RESTART,
    "rc-dying-child-fails": DYING_CHILD_FAILS,
    "rc-watch-mid-restart": WATCH_MID_RESTART,
    "rc-supervise-mid-restart": SUPERVISE_MID_RESTART,
}


def main():
    assert len({n[:24] for n in CASES}) == len(CASES) and max(map(len, CASES)) <= 24
    out = os.path.join(ROOT, "cases", "scenario-restart-closures.jsonl")
    with open(out, "w", encoding="ascii") as f:
        for name, steps in CASES.items():
            scenario = {"system": "sys", "steps": steps}
            f.write(json.dumps({"name": name, "args": ["scenario"], "stdin": json.dumps(scenario, ensure_ascii=True)}, ensure_ascii=True) + "\n")
    print(f"wrote {len(CASES)} scenarios to {os.path.relpath(out, ROOT)}")


if __name__ == "__main__":
    main()
