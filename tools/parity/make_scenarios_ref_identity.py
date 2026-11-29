#!/usr/bin/env python3
"""Writes cases/scenario-ref-identity.jsonl: the text of a ref (AC-REF-001.3: ActorRef.scala:186-188) and `compareTo`
(AC-REF-001.2: ActorRef.scala:123-131). Uids are random: the text of a known ref is normalized and the order of two
incarnations of one path is printed as "the uid decided", so every case is deterministic."""
import json, os, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from make_scenarios_3a import S, C, DO, EV, GONE  # noqa: E402

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))


def text(*refs):
    return {"op": "ref-text", "refs": list(refs)}


def order(a, b):
    return {"op": "ref-order", "a": a, "b": b}


# p/child, then another incarnation of p/child once the parent released the name
REBORN = [*S("p"), C("p", "child", "k"), EV("k", 1), DO("p", "stop", target="k"), GONE("p", "child"),
          C("p", "child", "k2"), EV("k2", 1)]

CASES = {
    # live actors carry a uid, `deadLetters` none; two incarnations of one path differ in text (ActorSelectionSpec.scala:139-143)
    "ref-text": [*REBORN, text("p", "k", "k2", "deadLetters"), {"op": "compare-refs", "a": "k", "b": "k2"}],
    # leaf names decide first, then the parents, then root after child; one path: the uid
    "ref-order": [*S("a"), *S("b"), C("a", "z", "az"), EV("az", 1), C("b", "c", "bc"), EV("bc", 1), order("a", "b"),
                  order("b", "a"), order("a", "a"), order("az", "b"), order("bc", "az"), order("a", "az"),
                  order("user", "a"), order("a", "user"), order("deadLetters", "a"), order("deadLetters", "deadLetters")],
    "ref-order-incarnation": [*REBORN, order("k", "k2"), order("k2", "k"), order("k2", "k2")],
}


def main():
    assert len({name[:24] for name in CASES}) == len(CASES), "case names must differ in the first 24 chars"
    out = os.path.join(ROOT, "cases", "scenario-ref-identity.jsonl")
    with open(out, "w", encoding="ascii") as f:
        for name, steps in CASES.items():
            scenario = {"system": "sys", "steps": steps}
            f.write(json.dumps({"name": name, "args": ["scenario"], "stdin": json.dumps(scenario, ensure_ascii=True)}, ensure_ascii=True) + "\n")
    print(f"wrote {len(CASES)} scenarios to {os.path.relpath(out, ROOT)}")


if __name__ == "__main__":
    main()
