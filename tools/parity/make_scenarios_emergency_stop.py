#!/usr/bin/env python3
"""Writes cases/scenario-emergency-stop.jsonl: the handling of a failure fails itself (AC-SUP-016,
`FaultHandling.scala:235-244`). "p" fails while its child "a" has terminated and is still listed, so the `Suspend` sent to it
becomes a `DeadLetter`; the mailbox of a `DeadLetter` subscriber refuses it with something that cannot be reported."""
import json, os, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from make_scenarios_3a import S, C, EV, NOW, TELL  # noqa: E402

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
ERRORS = {"op": "subscribe", "channel": "errors", "prefix": "", "as": "er", "causes": True}
REFUSING = {"op": "refusing-dead-letters"}

def watch(target):
    return {"op": "do", "ref": "w", "cmd": {"c": "watch", "target": target}}

def quiet(label, count):
    return {"op": "await-quiet", "target": label, "count": count, "ms": 300}

# "boom": `p` stops `a`, waits until `w` has seen it terminate, and throws a `NoStackTrace` exception; its `postStop` lists
# its children and creates "late"
FAILING = {"stop_and_await": {"msg": "boom", "child": "a", "hold": "gone"}, "throw_class": {"boom": "quiet"},
           "post_stop_children": True, "post_stop_spawn": "late"}

CASES = {
    "es-handling-fails": [
        ERRORS, REFUSING, *S("w", open_hold_on_terminated="gone"), *S("g", supervisor={"log-decisions": True}),
        C("g", "p", "p", **FAILING), EV("p", 1), C("p", "a", "a"), C("p", "b", "b"), EV("a", 1), EV("b", 1),
        watch("a"), watch("p"), TELL("p", "boom"), TELL("p", "ping"), EV("w", 3), EV("b", 2), EV("er", 1), quiet("er", 1),
        NOW("p"), NOW("a"), NOW("b"), NOW("w"), NOW("g"), NOW("er")],
    # the same with "a" as the only child: no child is left alive when "p" fails
    "es-only-child-gone": [
        ERRORS, REFUSING, *S("w", open_hold_on_terminated="gone"), *S("g", supervisor={"log-decisions": True}),
        C("g", "p", "p", **FAILING), EV("p", 1), C("p", "a", "a"), EV("a", 1), watch("a"), watch("p"), TELL("p", "boom"),
        EV("w", 3), EV("er", 1), quiet("er", 1), NOW("p"), NOW("a"), NOW("w"), NOW("g"), NOW("er")],
}

def main():
    path = os.path.join(ROOT, "cases", "scenario-emergency-stop.jsonl")
    with open(path, "w", encoding="utf-8") as out:
        for name, steps in CASES.items():
            stdin = json.dumps({"system": "sys", "steps": steps})
            out.write(json.dumps({"name": name, "args": ["scenario"], "stdin": stdin}) + "\n")
    print(f"{len(CASES)} cases -> {path}")

if __name__ == "__main__":
    main()
