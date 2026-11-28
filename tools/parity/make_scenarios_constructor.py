#!/usr/bin/env python3
"""Writes cases/scenario-constructor.jsonl: an actor that uses its context in its constructor (Q-CELL-8; AC-CELL-002.1).

Behaviour options (same names in Scenario.java and scenario.rs): `spawn-in-constructor: [{"name"?, "as", "behavior", "watch"?}]`
makes children, `log-constructor` records `self`, `sender` and the children seen by the constructor, `constructor-fails: [n, ..]`
makes those instances throw at the end of their constructor, and `receive-timeout` takes the moment `constructor`.

The events of two actors are never ordered against each other, except through the `before` constraints of `await-life`.
"""
import json, os, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from make_scenarios_3a import S, C, EV, NOW, TELL, DO  # noqa: E402

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
KIDS = DO("p", "children")
QUIET = lambda t, n, ms: {"op": "await-quiet", "target": t, "count": n, "ms": ms}
RESTART = {"decider": {"boom": "restart"}}


def child(label="k", name=None, watch=False, **cfg):
    behavior = {"kind": cfg.pop("kind", "log"), **{k.replace("_", "-"): v for k, v in cfg.items()}}
    spec = {"as": label, "behavior": behavior, "name": label if name is None else name}
    if name is False:
        del spec["name"]
    if watch:
        spec["watch"] = True
    return spec


def parent(*children, g_supervisor=None, **cfg):
    """`p`, under `g`, which records nothing but its own `pre-start`."""
    return [*S("g", supervisor=g_supervisor or RESTART),
            C("g", "p", "p", log_constructor=True, spawn_in_constructor=list(children), **cfg)]


CASES = {
    # the constructor sees itself, `deadLetters` as sender and the child it made; the child is registered under the actor
    "cc-registered": [*parent(child()), EV("p", 2), EV("k", 1), KIDS],
    # the actor made by `system.actorOf` (its `self` is the reference given out)
    "cc-top-level": [*S("p", log_constructor=True, spawn_in_constructor=[child()]), EV("p", 2), EV("k", 1), KIDS],
    # `SupervisorMiscSpec` "be able to create named children in its constructor"
    "cc-spec-named": [*S("p", log_constructor=True, spawn_in_constructor=[child("bob")], throw_on="boom"), EV("p", 2), EV("bob", 1),
                      TELL("p", "boom"), EV("p", 8), EV("bob", 3), KIDS],
    # the child is supervised by the actor whose constructor made it
    "cc-supervised": [*parent(child(throw_on="boom"), supervisor={"decider": {"boom": "restart"}, "log-decisions": True}),
                      EV("p", 2), EV("k", 1), TELL("k", "boom"), EV("k", 6), TELL("k", "after"), EV("k", 7), NOW("p")],
    # a restart stops the child and the constructor of the new instance takes the name again, once the old child is gone
    "cc-restart-replaces": [*parent(child(), throw_on="boom"), EV("p", 2), EV("k", 1), TELL("p", "boom"), EV("p", 8), EV("k", 3),
                            TELL("k", "after"), EV("k", 4), KIDS],
    # a `preRestart` that keeps the children: the survivor is restarted, the child made by the new constructor is not
    "cc-restart-keeps": [*parent(child(name=False), throw_on="boom", keep_children=True), EV("p", 2), EV("k", 1), TELL("p", "boom"),
                         EV("p", 7), {"op": "await-events", "target": "k", "count": 6, "sorted": True},
                         *S("z"), QUIET("z", 1, 300), {"op": "events-sorted", "target": "k"}, KIDS],
    # `setReceiveTimeout` in the constructor
    "cc-receive-timeout": [*S("p", receive_timeout={"constructor": 200, "timeout": 0}), EV("p", 2),
                           QUIET("p", 2, 600)],
}


def main():
    assert len({n[:24] for n in CASES}) == len(CASES) and max(map(len, CASES)) <= 24
    out = os.path.join(ROOT, "cases", "scenario-constructor.jsonl")
    with open(out, "w", encoding="ascii") as f:
        for name, steps in CASES.items():
            scenario = {"system": "sys", "steps": steps}
            f.write(json.dumps({"name": name, "args": ["scenario"], "stdin": json.dumps(scenario, ensure_ascii=True)}, ensure_ascii=True) + "\n")
    print(f"wrote {len(CASES)} scenarios to {os.path.relpath(out, ROOT)}")


if __name__ == "__main__":
    main()
