#!/usr/bin/env python3
"""Writes cases/scenario-fault-propagation.jsonl: `faultSuspend` and `faultResume` send to the children (AC-SUP-001,
`FaultHandling.scala:124-153`). "p" processes them while its child "a" has terminated and is still listed, so what is sent
to "a" becomes a `DeadLetter` and the mailbox of a `DeadLetter` subscriber runs on the thread of "p". "top" supervises "g",
which supervises "p": a failure of "g" suspends "p", and the `Resume` that "top" decides resumes it."""
import json, os, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from make_scenarios_3a import S, C, EV, NOW, TELL, DO, beh  # noqa: E402

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
ERRORS = {"op": "subscribe", "channel": "errors", "prefix": "", "as": "er", "causes": True}

def hooked(then, nth):
    return {"op": "hooked-dead-letters", "then": then, "nth": nth}

def opened(hold):
    return {"op": "open-hold", "hold": hold}

# "stop-a": `p` waits for "busy", stops `a` and waits until `w` has seen it terminate
STOPPING = {"msg": "stop-a", "after": "busy", "child": "a", "hold": "gone"}

def until_p_is_busy_and_top_decides(g_supervisor):
    """The tree, then `g` fails while `p` is in its turn: `Suspend` is in the system queue of `p`."""
    return [
        S("w", open_hold_on_terminated="gone")[0], EV("w", 1),
        *S("top", supervisor={"log-decisions": True, "hold": "decide", "decider": {"fail": "resume"}}),
        C("top", "g", "g", supervisor=g_supervisor, throw_on="fail"), EV("g", 1),
        C("g", "p", "p", stop_and_await=STOPPING), EV("p", 1), C("p", "a", "a"), C("p", "b", "b"), EV("a", 1), EV("b", 1),
        DO("w", "watch", target="a"), TELL("p", "stop-a"), EV("p", 2), TELL("g", "fail"), EV("top", 2)]

# the `Resume` of `g` to `p` is queued once `g` processes a later message
def resume_queued(g_events):
    return [opened("decide"), TELL("g", "echo"), EV("g", g_events)]

def pings():
    return [TELL("p", "ping"), TELL("b", "ping"), EV("p", 3)]

def nows(*labels):
    return [NOW(label) for label in labels]

def reaching(nth):
    """The mailbox sends through a selection to "b" while `p` sends to its children: nothing fails."""
    queued = resume_queued(3) if nth == 2 else []
    return [ERRORS, hooked("select", nth), *until_p_is_busy_and_top_decides({"log-decisions": True}), *queued,
            opened("busy"), opened("decide"), EV("b", 2), *pings(), EV("b", 3),
            {"op": "await-quiet", "target": "er", "count": 0, "ms": 300}, *nows("p", "a", "b", "g", "top", "er")]

def refusing(nth):
    """The mailbox refuses with something that cannot be reported, so the send of `p` throws: `p` fails with it."""
    queued = resume_queued(3) if nth == 2 else []
    decided = [EV("g", 4)] if nth == 2 else [opened("decide"), EV("g", 3)]
    return [ERRORS, hooked("refuse", nth), *until_p_is_busy_and_top_decides(
                {"log-decisions": True, "decider": {"unreportable": "resume"}}), *queued, opened("busy"), *decided,
            *pings(), {"op": "await-quiet", "target": "b", "count": 1, "ms": 500},
            {"op": "await-quiet", "target": "er", "count": 0, "ms": 300}, *nows("p", "a", "b", "g", "top", "er")]

def restart_with_a_gone():
    """`p` keeps its children when it restarts; "a" terminates while `preRestart` runs, so the `Recreate` sent to it, the
    first one `finishRecreate` sends, is refused (`FaultHandling.scala:292-297`)."""
    keeps = {"keep_children": True, "pre_restart_hold": "restart", "throw_on": "boom"}
    return [ERRORS, hooked("refuse", 1), *S("w"), *S("g", supervisor={"log-decisions": True, "decider": {"boom": "restart"}}),
            C("g", "p", "p", **keeps), EV("p", 1), C("p", "a", "a"), C("p", "b", "b"), EV("a", 1), EV("b", 1),
            DO("w", "watch", target="a"), TELL("p", "boom"), EV("p", 3), {"op": "stop", "ref": "a"}, EV("w", 2),
            opened("restart"), EV("p", 5), EV("b", 4), TELL("p", "ping"), TELL("b", "ping"), EV("p", 6), EV("b", 5),
            *nows("p", "b", "g", "er")]

def terminating_with_mail():
    """"a" is stopped with a message still in its mailbox: handing it to dead letters is refused while "a" terminates
    (`FaultHandling.scala:254-275`); then `p` is stopped."""
    return [ERRORS, hooked("refuse", 1), *S("w"), *S("g", supervisor={"log-decisions": True}),
            C("g", "p", "p", supervisor={"log-decisions": True}), EV("p", 1), C("p", "a", "a", "gate"), EV("a", 1),
            DO("w", "watch", target="a"), DO("w", "watch", target="p"), TELL("a", "block"), EV("a", 2),
            TELL("a", "left"), {"op": "stop", "ref": "a"}, {"op": "release"}, EV("w", 2),
            {"op": "stop", "ref": "p"}, EV("w", 3), {"op": "await-quiet", "target": "er", "count": 0, "ms": 300},
            *nows("p", "a", "w", "g", "er")]

def restart_after_a_failed_child():
    """"c" fails; "a" terminates while `p`, all-for-one, decides to restart, so the `Suspend` it sends to "a" first is
    refused. The `Failed` of "c" is still the current message of `p`: "c" is the perpetrator, it is not suspended again and
    the later `Resume` reaches it (`FaultHandling.scala:220-224,306`)."""
    deciding = {"log-decisions": True, "strategy": "all-for-one", "decider": {"boom": "restart"}, "hold": "decide"}
    return [ERRORS, hooked("refuse", 1), *S("w"),
            *S("g", supervisor={"log-decisions": True, "decider": {"unreportable": "resume"}}),
            C("g", "p", "p", supervisor=deciding), EV("p", 1), C("p", "a", "a"), C("p", "c", "c", throw_on="boom"),
            EV("a", 1), EV("c", 1), DO("w", "watch", target="a"), TELL("c", "boom"), EV("p", 2),
            {"op": "stop", "ref": "a"}, EV("w", 2), opened("decide"), EV("g", 2), TELL("c", "ping"), TELL("p", "ping"),
            EV("c", 3), EV("p", 3),
            {"op": "await-quiet", "target": "er", "count": 1, "ms": 300}, *nows("p", "a", "c", "g", "er")]

def forwarded_failed_from_itself():
    """`p` escalates the failure of "c"; `preRestart` of `p` sends that `Failed` to itself and the new instance throws on it.
    Its sender is `p`, so no child is the perpetrator (`FaultHandling.scala:221`): "c", which survived the restart, is
    suspended with `p` and processes nothing while "top" decides about the escalation of `g`."""
    deciding = {"log-decisions": True, "hold": "decide", "decider": {"failed": "resume"}}
    return [*S("top", supervisor=deciding),
            C("top", "g", "g", supervisor={"log-decisions": True, "decider": {"boom": "restart", "failed": "escalate"}}),
            EV("g", 1),
            C("g", "p", "p", supervisor={"log-decisions": True, "decider": {"boom": "escalate"}}, keep_children=True,
              pre_restart_forward=True, throw_on="@failed"),
            EV("p", 1), C("p", "c", "c", throw_on="boom"), EV("c", 1), TELL("c", "boom"), EV("top", 2), EV("c", 6),
            TELL("c", "ping"),
            {"op": "await-quiet", "target": "c", "count": 6, "ms": 500}, opened("decide"), EV("c", 7),
            TELL("p", "ping"), EV("p", 7), *nows("p", "c", "g", "top")]

CASES = {
    "fp-forwarded-failed-has-no-perpetrator": forwarded_failed_from_itself(),
    "fp-system-message-failure-keeps-the-perpetrator": restart_after_a_failed_child(),
    "fp-dead-letter-fails-while-terminating": terminating_with_mail(),
    "fp-restart-survivor-send-fails": restart_with_a_gone(),
    "fp-queue-reads-on-suspend": reaching(1),
    "fp-queue-reads-on-resume": reaching(2),
    "fp-suspend-send-fails": refusing(1),
    "fp-resume-send-fails": refusing(2),
}

def main():
    path = os.path.join(ROOT, "cases", "scenario-fault-propagation.jsonl")
    with open(path, "w", encoding="utf-8") as out:
        for name, steps in CASES.items():
            stdin = json.dumps({"system": "sys", "steps": steps})
            out.write(json.dumps({"name": name, "args": ["scenario"], "stdin": stdin}) + "\n")
    print(f"{len(CASES)} cases -> {path}")

if __name__ == "__main__":
    main()
