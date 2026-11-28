#!/usr/bin/env python3
"""Writes cases/scenario-receive-timeout.jsonl: `context.setReceiveTimeout` (AC-CELL-017, AC-CELL-007.3).

Behaviour option (same name in Scenario.java and scenario.rs): `receive-timeout: {"<moment>": ms | [ms, ...]}` sets each in turn, 0
turning it off. Moments: `pre-start`, `failing-pre-start`, `restart` (postRestart), `timeout` (one was received) and a message text.

The durations are far apart from the pauses, so a loaded machine does not change a trace. A pause is a bounded wait on an idle actor
`z`. Absences are only asserted where a runtime that got the rule wrong would have shown the message within the pause.
"""
import json, os, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from make_scenarios_3a import S, C, EV, NOW, TELL  # noqa: E402

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
PAUSE = lambda ms: {"op": "await-quiet", "target": "z", "count": 1, "ms": ms}
QUIET = lambda t, n, ms: {"op": "await-quiet", "target": t, "count": n, "ms": ms}
IDENTIFY = lambda t: {"op": "tell", "ref": t, "msg": {"special": "Identify", "id": "i"}}


def A(label, rules, **cfg):
    return S(label, receive_timeout=rules, **cfg)


def restarting(rules, supervisor=None, **cfg):
    """`g` restarts its child `c`, which fails on "crash"."""
    return [*S("g", supervisor=supervisor or {"decider": {"crash": "restart"}}), C("g", "c", "c", throw_on="crash", receive_timeout=rules, **cfg),
            EV("c", 1)]


CASES = {
    "rt-fires": [*A("a", {"pre-start": 200, "timeout": 0}), EV("a", 2), QUIET("a", 2, 600)],
    "rt-repeats": [*A("a", {"pre-start": 200}), EV("a", 4)],
    "rt-not-set": [*S("a"), TELL("a", "hello"), EV("a", 2), QUIET("a", 2, 600)],
    "rt-handler-on": [*A("a", {"on": 200, "timeout": 0}), TELL("a", "on"), EV("a", 3), QUIET("a", 3, 600)],
    "rt-handler-off": [*A("a", {"pre-start": 500, "off": 0}), TELL("a", "off"), EV("a", 2), QUIET("a", 2, 900)],
    "rt-last-wins": [*A("a", {"change": [60000, 200], "timeout": 0}), TELL("a", "change"), EV("a", 3), QUIET("a", 3, 600)],
    # 8 messages 150 ms apart: 1.2 s without a timeout of 600 ms, which then arrives
    "rt-reschedule": [*S("z"), *A("a", {"pre-start": 600, "timeout": 0}),
                      *[step for n in range(8) for step in (TELL("a", "tick"), EV("a", n + 2), PAUSE(150))], NOW("a"), EV("a", 10)],
    # an `Identify` every 150 ms for 1.2 s does not hold the timeout of 600 ms back
    "rt-identify": [*S("z"), *A("a", {"pre-start": 600, "timeout": 0}), *[step for _ in range(8) for step in (IDENTIFY("a"), PAUSE(150))],
                    NOW("a")],
    # `ReceiveTimeoutSpec`: "get the timeout when scheduled immediately on restart"
    "rt-restart-sets": [*restarting({"restart": 200, "timeout": 0}), TELL("c", "crash"), EV("c", 7), QUIET("c", 7, 600)],
    "rt-restart-keeps": [*restarting({"set": 500, "timeout": 0}), TELL("c", "set"), TELL("c", "crash"), EV("c", 8), QUIET("c", 8, 900)],
    # the timer restarts after the failed message too, so it fires after `Resume`
    "rt-resume": [*restarting({"set": 400, "timeout": 0}, supervisor={"decider": {"crash": "resume"}}), TELL("c", "set"), TELL("c", "crash"),
                  EV("c", 4), QUIET("c", 4, 700)],
    # the timer fires while the actor is suspended; the message waits in the mailbox and is delivered although the setting is off by then
    "rt-queued-suspended": [*S("z"), *restarting({"set": 500, "restart": 0}, supervisor={"decider": {"crash": "restart"}, "hold": "H"}),
                            TELL("c", "set"), TELL("c", "crash"), EV("c", 3), PAUSE(900), {"op": "open-hold", "hold": "H"}, EV("c", 8),
                            QUIET("c", 8, 900)],
    "rt-stop-cancels": [{"op": "subscribe", "channel": "dead-letters", "as": "dl"}, *S("z"),
                        *A("a", {"stop": 300}, kind="stop-on", msg="stop"), TELL("a", "stop"), {"op": "await-stopped", "ref": "a"}, PAUSE(800),
                        NOW("dl"), NOW("a")],
    # `faultCreate` turns it off: the instance made in place of the failed creation gets none
    "rt-create-again": [*S("g", supervisor={"decider": {"pekko://sys/user/g/c: exception during creation, root cause message: [init]": "restart"}}),
                        C("g", "c", "c", throw_in_prestart="once", receive_timeout={"failing-pre-start": 300}), EV("c", 2), QUIET("c", 2, 900),
                        NOW("c")],
}


# 30 000 000 s: more ticks of 10 ms than the scheduler counts
TOO_LONG = 30_000_000_000
ERRORS = lambda prefix: {"op": "subscribe", "channel": "errors", "prefix": prefix, "as": "errs"}
CASES.update({
    # `create`: the refused schedule is an ActorInitializationException; the instance is dropped without postStop
    "rt-too-long-create": [ERRORS(""), *S("z"), {"op": "spawn", "name": "a", "as": "a", "behavior": {"kind": "log", "receive-timeout": {"pre-start": TOO_LONG}}},
                           EV("errs", 1), TELL("a", "hello"), PAUSE(500), NOW("a"), NOW("errs")],
    # `finishRecreate`: a PostRestartException, which stops the actor
    "rt-too-long-restart": [ERRORS(""), *restarting({"restart": TOO_LONG}), TELL("c", "crash"), EV("errs", 2), EV("c", 7),
                            QUIET("c", 7, 500), NOW("errs")],
    # set by a message: each message's turn ends in an uncaught error, and the actor goes on
    "rt-too-long-message": [ERRORS(""), *S("z"), *A("a", {"big": TOO_LONG}), TELL("a", "big"), TELL("a", "one"), TELL("a", "two"), EV("a", 4),
                            EV("errs", 3), PAUSE(700), NOW("a"), NOW("errs")],
    # the throw ends the turn: on one thread, what was left in the mailbox runs after the actor already scheduled
    "rt-too-long-turn": [*S("holder", kind="gate"), *A("a", {"big": TOO_LONG}), *S("b"), TELL("holder", "block"), EV("holder", 2),
                         TELL("a", "big"), TELL("a", "one"), TELL("b", "next"), {"op": "release"}, {"op": "await-order", "count": 4}],
    # a handler slower than the timeout: `next`, sent after it would have fired, is not behind a ReceiveTimeout
    "rt-slow-handler": [*S("z"), *A("a", {"pre-start": 500, "timeout": 0}, kind="gate"), TELL("a", "block"), EV("a", 2), PAUSE(900),
                        TELL("a", "next"), {"op": "release"}, EV("a", 4)],
    # `PreRestartException` names the class of the ReceiveTimeout that was being processed
    "rt-class-in-restart": [ERRORS(""), *A("a", {"pre-start": 200}, throw_on="@timeout", pre_restart_throws="pr"), EV("errs", 2)],
})
# publish what Pekko reports through `log.error` too
LOG_ERRORS = {"rt-too-long-message"}
ONE_THREAD = {"rt-too-long-turn": {"parallelism": 1, "throughput": 10}}


def main():
    assert len({n[:24] for n in CASES}) == len(CASES) and max(map(len, CASES)) <= 24
    out = os.path.join(ROOT, "cases", "scenario-receive-timeout.jsonl")
    with open(out, "w", encoding="ascii") as f:
        for name, steps in CASES.items():
            scenario = {"system": "sys", "steps": steps, **({"log-errors": True} if name in LOG_ERRORS else {}),
                        **({"dispatcher": ONE_THREAD[name]} if name in ONE_THREAD else {})}
            f.write(json.dumps({"name": name, "args": ["scenario"], "stdin": json.dumps(scenario, ensure_ascii=True)}, ensure_ascii=True) + "\n")
    print(f"wrote {len(CASES)} scenarios to {os.path.relpath(out, ROOT)}")


if __name__ == "__main__":
    main()
