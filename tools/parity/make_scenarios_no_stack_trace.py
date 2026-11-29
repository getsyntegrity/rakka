#!/usr/bin/env python3
"""Writes cases/scenario-no-stack-trace.jsonl: deciders that classify a Kill and a death pact by
`scala.util.control.NoStackTrace` (Q-CELL-11, AC-DW-007, AC-CELL-004, AC-SUP-017), alone and against other classes."""
import json, os, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from make_scenarios_3a import S, C, DO, EV, NOW, TELL  # noqa: E402

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
TRAIT = "scala.util.control.NoStackTrace"
KILLED, PACT = "org.apache.pekko.actor.ActorKilledException", "org.apache.pekko.actor.DeathPactException"
PEKKO, RUNTIME = "org.apache.pekko.PekkoException", "java.lang.RuntimeException"
KILL = {"op": "tell", "ref": "c", "msg": {"special": "Kill"}}
LOGS = {"op": "subscribe", "channel": "logs", "prefix": "", "as": "lg", "causes": True}

def settled(label, count):
    return [EV(label, count), {"op": "await-quiet", "target": label, "count": count, "ms": 300}, NOW(label)]

def pair(match):
    """`p`, which records what it decides by `match`, under `g`, which resumes whatever `p` escalates"""
    return [LOGS, *S("g", supervisor={"match": [["java.lang.Throwable", "resume"]], "log-decisions": True}),
            C("g", "p", "p", supervisor={"match": match, "log-decisions": True})]

def killed(directive, *match):
    """`c` is killed; "next" reaches it unless it is stopped"""
    after = [] if directive == "stop" else [TELL("c", "next")]
    count = {"resume": 2, "stop": 2, "restart": 6}[directive]
    return [*pair(list(match)), C("p", "c", "c"), EV("c", 1), KILL, EV("p", 2), *after, *settled("c", count),
            NOW("p"), *settled("lg", 1)]

def pact(directive, *match):
    """`w` watches `d` and does not handle `Terminated`; `d` is stopped"""
    after = [] if directive == "stop" else [TELL("w", "next")]
    count = {"resume": 2, "stop": 2, "restart": 6}[directive]
    return [*pair(list(match)), C("p", "d", "d"), EV("d", 1), C("p", "w", "w", ignore_terminated=True), EV("w", 1),
            DO("w", "watch", target="d"), DO("p", "stop", target="d"), EV("p", 2), *after, *settled("w", count),
            NOW("p"), *settled("lg", 1)]

def unmarked(**behaviour):
    """a failure that is no `NoStackTrace` passes a decider that only knows the trait: `p` escalates it"""
    return [*pair([[TRAIT, "stop"]]), C("p", "c", "c", **behaviour)]

CASES = {
    "nst-kill-resume": killed("resume", [TRAIT, "resume"]),
    "nst-kill-restart": killed("restart", [TRAIT, "restart"]),
    "nst-kill-stop": killed("stop", [TRAIT, "stop"]),
    "nst-kill-trait-first": killed("resume", [TRAIT, "resume"], [KILLED, "stop"]),
    "nst-kill-class-first": killed("stop", [KILLED, "stop"], [TRAIT, "resume"]),
    "nst-kill-parent-first": killed("stop", [PEKKO, "stop"], [TRAIT, "resume"]),
    "nst-kill-before-runtime": killed("resume", [TRAIT, "resume"], [RUNTIME, "stop"]),
    "nst-kill-other-class": killed("resume", [PACT, "stop"], [TRAIT, "resume"]),
    "nst-pact-resume": pact("resume", [TRAIT, "resume"]),
    "nst-pact-restart": pact("restart", [TRAIT, "restart"]),
    "nst-pact-stop": pact("stop", [TRAIT, "stop"]),
    "nst-pact-trait-first": pact("resume", [TRAIT, "resume"], [PACT, "stop"]),
    "nst-pact-class-first": pact("stop", [PACT, "stop"], [TRAIT, "resume"]),
    "nst-pact-parent-first": pact("stop", [RUNTIME, "stop"], [TRAIT, "resume"]),
    "nst-pact-other-class": pact("resume", [KILLED, "stop"], [TRAIT, "resume"]),
    # `DeathWatchSpec` "fail a monitor which does not handle Terminated()", decided by the trait alone
    "nst-kill-then-pact": [*pair([[TRAIT, "stop"]]), C("p", "c", "c"), EV("c", 1), C("p", "w", "w", ignore_terminated=True),
                           EV("w", 1), DO("w", "watch", target="c"), KILL, EV("p", 3), EV("w", 2), *settled("p", 3),
                           NOW("c"), NOW("w"), *settled("lg", 2)],
    "nst-user-unmarked": [*unmarked(throw_class={"boom": "user"}), EV("c", 1), TELL("c", "boom"), EV("g", 2),
                          TELL("c", "next"), *settled("c", 3), NOW("p"), NOW("g")],
    "nst-state-unmarked": [*unmarked(throw_on="boom"), EV("c", 1), TELL("c", "boom"), EV("g", 2),
                           TELL("c", "next"), *settled("c", 3), NOW("p"), NOW("g")],
}

def main():
    assert len({n[:24] for n in CASES}) == len(CASES) and max(map(len, CASES)) <= 24
    out = os.path.join(ROOT, "cases", "scenario-no-stack-trace.jsonl")
    with open(out, "w", encoding="ascii") as f:
        for name, steps in CASES.items():
            scenario = {"system": "sys", "steps": steps}
            f.write(json.dumps({"name": name, "args": ["scenario"], "stdin": json.dumps(scenario, ensure_ascii=True)}, ensure_ascii=True) + "\n")
    print(f"wrote {len(CASES)} scenarios to {os.path.relpath(out, ROOT)}")

if __name__ == "__main__":
    main()
