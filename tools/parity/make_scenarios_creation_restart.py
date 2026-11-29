#!/usr/bin/env python3
"""Writes cases/scenario-creation-restart.jsonl: the order in which a restarted parent restarts its survivors (AC-CELL-007.3) and
the supervision of a creation that fails in `preStart` (AC-CELL-002.2).

One dispatcher thread (`parallelism: 1`) makes the order in which the survivors run the order in which they were told to restart.
"""
import json, os, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from make_scenarios_3a import S, C, EV, NOW, TELL, CHILDREN  # noqa: E402

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
ONE_THREAD = {"parallelism": 1, "throughput": 5}
FAILED_INIT = "pekko://sys/user/g/c: exception during creation, root cause message: [init]"
CHANGING = {"op": "subscribe", "channel": "errors", "prefix": "changing ", "as": "er"}


def supervisor(directive, max_retries=None):
    cfg = {"decider": {FAILED_INIT: directive}, "log-decisions": True}
    return cfg if max_retries is None else {**cfg, "max": max_retries}


# the survivors are made in another order than their names sort in
SURVIVORS = ["c", "a", "b"]
ORDER = [["p:post-restart", "a:pre-restart"], ["a:pre-restart", "b:pre-restart"], ["b:pre-restart", "c:pre-restart"]]

CASES = {
    "sv-restart-name-order": (ONE_THREAD, [
        *S("g", supervisor={"decider": {"boom": "restart"}}), C("g", "p", "p", keep_children=True, throw_on="boom"),
        *[C("p", name, name) for name in SURVIVORS], *[EV(name, 1) for name in SURVIVORS], TELL("p", "boom"),
        # 2 pre-starts of g and p, 3 of the survivors, 2 of p's restart, 4 of each survivor's restart (the default hooks)
        {"op": "await-life", "count": 19, "before": ORDER}]),
    # `ActorLifeCycleSpec` "not break supervisor strategy due to unhandled exception in preStart": three retries, then stopped
    "cf-prestart-retries": (None, [
        CHANGING, *S("g", supervisor=supervisor("restart", 3)), C("g", "c", "c", throw_in_prestart=True),
        {"op": "await-stopped", "ref": "c"}, EV("c", 4), EV("er", 3), EV("g", 5), NOW("c"), CHILDREN("g")]),
    # `SupervisorSpec` "supervise exceptions on child actor initialize": the second creation works
    "cf-prestart-restart-ok": (None, [
        CHANGING, *S("g", supervisor=supervisor("restart")), C("g", "c", "c", throw_in_prestart="once"), EV("c", 2), EV("er", 1),
        TELL("c", "ping"), EV("c", 3), NOW("c"), NOW("g")]),
}


def main():
    assert max(map(len, CASES)) <= 24
    out = os.path.join(ROOT, "cases", "scenario-creation-restart.jsonl")
    with open(out, "w", encoding="ascii") as f:
        for name, (dispatcher, steps) in CASES.items():
            scenario = {"system": "sys", **({"dispatcher": dispatcher} if dispatcher else {}), "steps": steps}
            f.write(json.dumps({"name": name, "args": ["scenario"], "stdin": json.dumps(scenario, ensure_ascii=True)}, ensure_ascii=True) + "\n")
    print(f"wrote {len(CASES)} scenarios to {os.path.relpath(out, ROOT)}")


if __name__ == "__main__":
    main()
