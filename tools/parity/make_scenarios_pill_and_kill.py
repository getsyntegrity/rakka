#!/usr/bin/env python3
"""Writes cases/scenario-pill-and-kill.jsonl: the assertion A1 of `PoisonPill` (AC-CELL-011) and of `Kill` (AC-CELL-012).

`pp-replies-then-stop` is ActorRefSpec.scala:422-440 ("stop when sent a poison pill"): `p` is the sender of both requests. A holder
keeps the only thread while the two requests and the pill are queued, so the order does not depend on timing. The watch comes after
`k` has stopped.
`kl-restart-hooks` is ActorRefSpec.scala:442-463 ("restart when Kill:ed"): every Throwable restarts, and the hooks of the child only
record. `ping` shows that the instance of generation 1 receives.
"""
import json, os, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from make_scenarios_3a import S, C, EV, NOW, PILL, TELL, WATCH  # noqa: E402

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
RESTART_ALL = {"match": [["java.lang.Throwable", "restart"]], "max": 2, "log-decisions": True}

CASES = {
    "pp-replies-then-stop": [*S("holder", kind="gate"), *S("p"), *S("k", kind="echo"), TELL("holder", "block"), EV("holder", 2),
                             TELL("k", "five", "p"), TELL("k", "null", "p"), PILL("k"), {"op": "release"}, EV("p", 3),
                             {"op": "await-stopped", "ref": "k"}, WATCH("p", "k"), EV("p", 4), NOW("p"), NOW("k")],
    "kl-restart-hooks": [*S("p", supervisor=RESTART_ALL),
                         C("p", "c", "c", keep_children=True, post_restart_without_pre_start=True, log_generation=True), EV("c", 1),
                         {"op": "tell", "ref": "c", "msg": {"special": "Kill"}}, EV("c", 3), TELL("c", "ping"), EV("c", 4), NOW("c"),
                         NOW("p")],
}
ONE_THREAD = {"pp-replies-then-stop": {"parallelism": 1, "throughput": 5}}


def main():
    assert len({n[:24] for n in CASES}) == len(CASES) and max(map(len, CASES)) <= 24
    out = os.path.join(ROOT, "cases", "scenario-pill-and-kill.jsonl")
    with open(out, "w", encoding="ascii") as f:
        for name, steps in CASES.items():
            scenario = {"system": "sys", "steps": steps, **({"dispatcher": ONE_THREAD[name]} if name in ONE_THREAD else {})}
            f.write(json.dumps({"name": name, "args": ["scenario"], "stdin": json.dumps(scenario, ensure_ascii=True)}, ensure_ascii=True) + "\n")
    print(f"wrote {len(CASES)} scenarios to {os.path.relpath(out, ROOT)}")


if __name__ == "__main__":
    main()
