#!/usr/bin/env python3
"""Writes cases/scenario-interrupted.jsonl: a thrown `java.lang.InterruptedException` (AC-CELL-021, AC-CELL-009, AC-SUP-017 A4).
Only what is observable without the interrupt flag of a JVM thread, which Rakka has no counterpart for."""
import json, os, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from make_scenarios_3a import S, C, EV, NOW, TELL  # noqa: E402

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
LOGS = {"op": "subscribe", "channel": "logs", "prefix": "", "as": "lg", "causes": True}
STOPPED = {"op": "await-stopped", "ref": "c"}
AIE, INIT = "org.apache.pekko.actor.ActorInterruptedException", "org.apache.pekko.actor.ActorInitializationException"
IE = "java.lang.InterruptedException"

def logged(count):
    return [EV("lg", count), {"op": "await-quiet", "target": "lg", "count": count, "ms": 300}, NOW("lg")]

def settled(label, count):
    return [EV(label, count), {"op": "await-quiet", "target": label, "count": count, "ms": 300}, NOW(label)]

def pair(**sup):
    """`p`, which records what it decides, under the top-level `g`"""
    return [LOGS, *S("g", supervisor={"log-decisions": True}), C("g", "p", "p", supervisor={"log-decisions": True, **sup})]

def receiving(kind, events, **sup):
    """`c` throws the throwable of `kind` on "boom" and then receives "next" if it is still alive"""
    return [*pair(**sup), C("p", "c", "c", throw_class={"boom": kind}, log_generation=True), EV("c", 1),
            TELL("c", "boom"), TELL("c", "next"), *settled("c", events), NOW("p")]

def creating(moment, **sup):
    return [*pair(**sup), C("p", "c", "c", interrupt_in=[moment]), STOPPED]

# the decider that would stop an `InterruptedException` itself: it resumes the wrapper as the runtime exception it is
WRAPPED = [[IE, "stop"], ["java.lang.RuntimeException", "resume"]]
# a created-again actor is refused: resume or restart the failed creation, stop what comes of it
AGAIN = lambda directive: [[INIT, directive], ["java.lang.AssertionError", "stop"]]

CASES = {
    "ie-receive-restart": [*receiving("interrupted", 7), *logged(1)],
    "ie-receive-resume": [*receiving("interrupted", 3, match=WRAPPED), *logged(1)],
    "ie-no-message": [*receiving("interrupted-silent", 7), *logged(1)],
    "ie-subclass": [*receiving("interrupted-sub", 7), *logged(1)],
    "ie-escalated": [*receiving("interrupted", 3, match=[[AIE, "escalate"]]), *settled("p", 6), NOW("g"), *logged(1)],
    "ie-decider": [*pair(**{"interrupt-in": ["decider"]}),C("p", "c", "c", throw_on="boom"), EV("c", 1), TELL("c", "boom"),
                   EV("g", 2), STOPPED, *logged(1), NOW("g")],
    "ie-prestart-stop": [*creating("pre-start"), NOW("c"), NOW("p"), *logged(1)],
    "ie-constructor-stop": [*creating("constructor"), NOW("p"), *logged(1)],
    "ie-create-resume": [*creating("pre-start", match=AGAIN("resume")), *logged(3), NOW("c"), NOW("p")],
    "ie-create-restart": [*creating("pre-start", match=AGAIN("restart")), *logged(3), NOW("c"), NOW("p")],
    "ie-pre-restart": [*pair(), C("p", "c", "c", throw_on="boom", interrupt_in=["pre-restart"]), EV("c", 1), TELL("c", "boom"),
                       TELL("c", "next"), *settled("c", 6), *logged(2)],
    "ie-post-restart": [*pair(), C("p", "c", "c", throw_on="boom", interrupt_in=["post-restart"]), EV("c", 1), TELL("c", "boom"),
                        STOPPED, NOW("c"), NOW("p"), *logged(2)],
    "ie-post-stop": [*pair(), C("p", "c", "c", interrupt_in=["post-stop"]), EV("c", 1),
                     {"op": "stop", "ref": "c"}, STOPPED, NOW("c"), *logged(1)],
}

def main():
    assert len({n[:24] for n in CASES}) == len(CASES) and max(map(len, CASES)) <= 24
    out = os.path.join(ROOT, "cases", "scenario-interrupted.jsonl")
    with open(out, "w", encoding="ascii") as f:
        for name, steps in CASES.items():
            scenario = {"system": "sys", "steps": steps}
            f.write(json.dumps({"name": name, "args": ["scenario"], "stdin": json.dumps(scenario, ensure_ascii=True)}, ensure_ascii=True) + "\n")
    print(f"wrote {len(CASES)} scenarios to {os.path.relpath(out, ROOT)}")

if __name__ == "__main__":
    main()
