#!/usr/bin/env python3
"""Writes cases/scenario-lifecycle-debug.jsonl: the Debug events of `pekko.actor.debug.lifecycle` whose text names no actor
(AC-CELL-007.1, 007.3, 023).

Step and behaviour options (same names in Scenario.java and scenario.rs): `debug-lifecycle` turns the setting on; `subscribe` with
`channel: "debug"` records those events (of `source` only, when given); `mark: "<subscriber>"` makes an actor tell that subscriber
when it enters a hook or receives a message, so an event is placed between hooks.

Events of two actors reach one collector only where one actor's event causes the other's.
"""
import json, os, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from make_scenarios_3a import S, C, EV, TELL  # noqa: E402

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
QUIET = lambda t, n: {"op": "await-quiet", "target": t, "count": n, "ms": 300}


def D(label, source=None):
    return {"op": "subscribe", "channel": "debug", "as": label, **({"source": "pekko://sys/user/" + source} if source else {})}


def child(supervisor=None, **cfg):
    """`d` reads the events of `g/c`, a child that fails on "crash"."""
    return [D("d", "g/c"), *S("g", supervisor=supervisor or {"decider": {"crash": "restart"}}),
            C("g", "c", "c", throw_on="crash", mark="d", **cfg), EV("c", 1)]


# a restart that went well ends with the message sent after it
RESTART = [TELL("c", "crash"), TELL("c", "after"), EV("d", 7), QUIET("d", 7)]
CASES = {
    "ld-restart": [*child(), *RESTART],
    "ld-restart-off": [*child(), TELL("c", "crash"), TELL("c", "after"), EV("d", 5), QUIET("d", 5)],
    # published before `preRestart` even if it throws, which does not hold "restarted" back
    "ld-pre-restart-throws": [*child(pre_restart_throws="pr"), TELL("c", "crash"), TELL("c", "after"), EV("d", 6), QUIET("d", 6)],
    # an actor that never had an instance does not restart: no "restarting" when `Recreate` becomes `Create`
    "ld-recreate-into-create": [D("d", "g/c"), *S("g", supervisor={"decider": {
        "pekko://sys/user/g/c: exception during creation, root cause message: [init]": "restart"}}),
        C("g", "c", "c", throw_in_prestart="once", mark="d"), TELL("c", "after"), EV("d", 1), QUIET("d", 1)],
    "ld-resume": [*child(supervisor={"decider": {"crash": "resume"}}), TELL("c", "crash"), TELL("c", "after"), EV("d", 2), QUIET("d", 2)],
    # restarted after a `postRestart` that threw (failed fatally): "restarting" again although `preRestart` is skipped
    "ld-fatal-restart": [*child(throw_in_post_restart="once", supervisor={"decider": {
        "crash": "restart", "pekko://sys/user/g/c: exception post restart (class java.lang.IllegalStateException)": "restart"}}),
        TELL("c", "crash"), TELL("c", "after"), EV("d", 9), QUIET("d", 9)],
    # the survivor restarts once its parent has "restarted"
    "ld-survivor": [D("d"), *S("g", supervisor={"decider": {"crash": "restart"}}), C("g", "p", "p", throw_on="crash", keep_children=True, mark="d"),
                    EV("p", 1), C("p", "k", "k", mark="d"), EV("k", 1), TELL("p", "crash"), EV("d", 10), QUIET("d", 10)],
}
OFF = {"ld-restart-off"}


def main():
    assert max(map(len, CASES)) <= 24
    out = os.path.join(ROOT, "cases", "scenario-lifecycle-debug.jsonl")
    with open(out, "w", encoding="ascii") as f:
        for name, steps in CASES.items():
            scenario = {"system": "sys", "steps": steps, **({} if name in OFF else {"debug-lifecycle": True})}
            f.write(json.dumps({"name": name, "args": ["scenario"], "stdin": json.dumps(scenario, ensure_ascii=True)}, ensure_ascii=True) + "\n")
    print(f"wrote {len(CASES)} scenarios to {os.path.relpath(out, ROOT)}")


if __name__ == "__main__":
    main()
