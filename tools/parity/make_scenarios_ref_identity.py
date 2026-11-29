#!/usr/bin/env python3
"""Writes cases/scenario-ref-identity.jsonl: the text of a ref (AC-REF-001.3: ActorRef.scala:186-188) and `compareTo`
(AC-REF-001.2: ActorRef.scala:123-131), and the string forms and equality of an `ActorSelection` (AC-REF-026:
ActorSelection.scala:112-163, ActorSelectionSpec.scala:337-359; `st-*`). Uids are random: the text of a known ref is normalized and the order of two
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

def text_of(path, keep=None):
    """the forms of `system.actorSelection(path)`"""
    return {"op": "selection-text", "path": path, **({"keep": keep} if keep else {})}


def text_in(actor, path, keep=None):
    """the forms of `context.actorSelection(path)` inside an actor"""
    return DO(actor, "selection-text", path=path, **({"keep": keep} if keep else {}))


def same(a, b):
    return {"op": "selection-compare", "a": a, "b": b}


# the tree of ActorSelectionSpec: c1, c2, c2/c21
SPEC_TREE = [*S("c1"), *S("c2"), C("c2", "c21", "c21"), EV("c21", 1)]

CASES = {
    # live actors carry a uid, `deadLetters` none; two incarnations of one path differ in text (ActorSelectionSpec.scala:139-143)
    "ref-text": [*REBORN, text("p", "k", "k2", "deadLetters"), {"op": "compare-refs", "a": "k", "b": "k2"}],
    # leaf names decide first, then the parents, then root after child; one path: the uid
    "ref-order": [*S("a"), *S("b"), C("a", "z", "az"), EV("az", 1), C("b", "c", "bc"), EV("bc", 1), order("a", "b"),
                  order("b", "a"), order("a", "a"), order("az", "b"), order("bc", "az"), order("a", "az"),
                  order("user", "a"), order("a", "user"), order("deadLetters", "a"), order("deadLetters", "deadLetters")],
    "ref-order-incarnation": [*REBORN, order("k", "k2"), order("k2", "k"), order("k2", "k2")],
    # anchored at an actor (a relative path), whose uid prints; `/` anchors at the root; `?` starts the URI query
    "st-context": [*SPEC_TREE, *[text_in("c21", path) for path in (
        "../*/hello", "..", "x//y/", "a#5", "*", "b?x", "/", "/user/c2")], text_in("c2", "c21"), text_in("c2", "../*/hello")],
    # anchored at the root guardian or at `deadLetters`, from the system
    "st-system": [*SPEC_TREE, *[text_of(path) for path in (
        "pekko://sys/user/c2", "pekko://sys/user/c2/c21", "/user/c2", "user/c2/c21", "/user/c2/", "/user/*/c?1", "/../..",
        "", "/", "/deadLetters", "pekko://other/user/c2", "pekko://sys", "pekko:sys", "not a path")]],
    # equality and hash: the anchor (with its uid) and the elements, not the text the selection was made from
    "st-compare": [
        *SPEC_TREE, text_in("c21", "../*/hello", "a"), text_in("c21", "../*/hello", "again"),
        text_in("c21", "..//*/hello/", "slashes"), text_in("c2", "../*/hello", "other-anchor"),
        text_in("c21", "../*/hell", "other-element"), text_in("c21", "../*", "shorter"),
        text_in("c21", "../x/hello", "name-not-pattern"), same("a", "again"), same("a", "slashes"), same("a", "other-anchor"),
        same("a", "other-element"), same("a", "shorter"), same("a", "name-not-pattern"), text_of("/user/c2", "absolute"),
        text_of("user/c2", "relative"), text_of("pekko://sys/user/c2", "uri"), text_in("c1", "/user/c2", "from-actor"),
        same("absolute", "relative"), same("absolute", "uri"), same("absolute", "from-actor"), same("absolute", "a")],
    # another incarnation of the anchor is another selection
    "st-incarnation": [*REBORN[:3], text_in("k", "x", "first"), *REBORN[3:], text_in("k2", "x", "second"),
                       same("first", "second"), same("second", "second")],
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
