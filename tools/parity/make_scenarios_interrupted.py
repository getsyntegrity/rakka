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

def carried(moment):
    """The same creation, showing the actor the failure carries, to the decider and to a log subscriber"""
    return [{**LOGS, "payload": True}, *creating(moment, **{"log-payload": True})[1:], NOW("p"), *logged(1)]

# `ActorModelSpec.scala:423-456`: two interruptions between messages, with its message "Ping!" and its sequence
SPEC_SENDS = ["foo", "bar", "Ping!", "foo2", "Ping!", "bar2"]

# the decider that would stop an `InterruptedException` itself: it resumes the wrapper as the runtime exception it is
WRAPPED = [[IE, "stop"], ["java.lang.RuntimeException", "resume"]]
# a created-again actor is refused: resume or restart the failed creation, stop what comes of it
AGAIN = lambda directive: [[INIT, directive], ["java.lang.AssertionError", "stop"]]

def child_suspended():
    """`d`, child of the interrupted `c`, receives nothing while `p`'s decider holds the decision, and then it does.
    `d` stays inside the receive of "block" until `release`: its `Suspend` is queued by then (it precedes the `Failed` that
    `p` has decided on), so it is handled before the next user message. A `d` that was merely idle could still be between
    that check and its next dequeue."""
    return [*pair(match=[[AIE, "resume"]], hold="H"), C("p", "c", "c", throw_class={"boom": "interrupted"}, log_generation=True),
            EV("c", 1), C("c", "d", "d", kind="gate"), EV("d", 1), TELL("d", "block"), EV("d", 2), TELL("c", "boom"), EV("p", 2),
            TELL("d", "during"), {"op": "release"}, {"op": "await-quiet", "target": "d", "count": 2, "ms": 300}, NOW("d"),
            {"op": "open-hold", "hold": "H"}, *settled("d", 3), TELL("c", "next"), *settled("c", 3), NOW("p"), *logged(1)]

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
    "ie-receive-twice": [*pair(), C("p", "c", "c", throw_class={"Ping!": "interrupted"}, log_generation=True), EV("c", 1),
                         *(TELL("c", text) for text in SPEC_SENDS), *settled("c", 15), NOW("p"), *logged(2)],
    "ie-prestart-actor": carried("pre-start"),
    "ie-ctor-actor": carried("constructor"),
    "ie-child-suspended": child_suspended(),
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
