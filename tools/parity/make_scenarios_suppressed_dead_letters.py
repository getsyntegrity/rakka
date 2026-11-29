#!/usr/bin/env python3
"""Writes cases/scenario-suppressed-dead-letters.jsonl: a message marked `DeadLetterSuppression` that is not delivered is a
`SuppressedDeadLetter(message, sender, deadLetters)` and no `DeadLetter` (AC-CELL-011, AC-CELL-013.3, AC-MBX-021, AC-REF-016).

System messages are private to Pekko, so both harnesses render them as `{"class":"?"}`: a second `stop` of a stopped actor sends
its `Terminate`, and an actor held in `postStop` notifies a watcher that has stopped in the meantime.
"""
import json, os, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from make_scenarios_3a import S, C, EV, TELL, WATCH, STOP, STOPC, PILL  # noqa: E402

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
SUBSCRIBE = [{"op": "subscribe", "channel": channel, "as": label} for channel, label in
             (("dead-letters", "dl"), ("suppressed-dead-letters", "sdl"), ("all-dead-letters", "all"))]
RELEASE = {"op": "release"}
STOPPED = lambda ref: {"op": "await-stopped", "ref": ref}


def quiet(label, count):
    return {"op": "await-quiet", "target": label, "count": count, "ms": 300}


def expect(suppressed, dead):
    """exactly `suppressed` suppressed dead letters and `dead` dead letters, and both on the `AllDeadLetters` channel"""
    return [EV("all", suppressed + dead), quiet("all", suppressed + dead), quiet("sdl", suppressed), quiet("dl", dead)]


CASES = {
    # the recipient of a suppressed message is `deadLetters`; of a dead letter, the stopped actor
    "sdl-pill-to-stopped": [
        *S("from"), *S("a"), STOP("a"), STOPPED("a"), *SUBSCRIBE, TELL("a", {"special": "PoisonPill"}, "from"), PILL("a"),
        TELL("a", "after"), *expect(2, 1)],
    "sdl-to-dead-letters": [
        *S("from"), *SUBSCRIBE, TELL("deadLetters", {"special": "PoisonPill"}, "from"), PILL("deadLetters"),
        TELL("deadLetters", "normal", "from"), *expect(2, 1)],
    "sdl-terminate-of-stopped": [*S("a"), STOP("a"), STOPPED("a"), *SUBSCRIBE, STOP("a"), *expect(1, 0)],
    # the pill is still queued when the mailbox closes
    "sdl-pill-pending-close": [
        *S("a", post_stop_gate=True), *SUBSCRIBE, STOP("a"), EV("a", 2), PILL("a"), quiet("all", 0), RELEASE, *expect(1, 0)],
    # `w` stops while `c` is in `postStop`: the death notification of `c` finds the mailbox of `w` closed
    "sdl-notice-dead-watcher": [
        *S("c", post_stop_gate=True), *S("w"), WATCH("w", "c"), *SUBSCRIBE, STOP("c"), EV("c", 2), STOP("w"), STOPPED("w"),
        quiet("all", 0), RELEASE, *expect(1, 0)],
    # `DeadLetterSupressionSpec`: a user's own `DeadLetterSuppression`, to a stopped actor, to `deadLetters` and selecting it
    "sdl-user-marker": [
        *S("from"), *S("a"), STOP("a"), STOPPED("a"), *SUBSCRIBE, TELL("a", {"suppressed": "stopped"}, "from"),
        TELL("deadLetters", {"suppressed": "direct"}, "from"),
        {"op": "select", "path": "/deadLetters", "msg": {"suppressed": "selected"}, "from": "from"}, *expect(3, 0)],
    # `c` is held in a turn while two messages of `from` queue and its parent stops it: `cleanUp` keeps sender, recipient and order
    "sdl-cleanup-keeps-sender": [
        *S("from"), *S("p"), C("p", "c", "c", "gate"), *SUBSCRIBE, TELL("c", "block"), EV("c", 2), TELL("c", "one", "from"),
        TELL("c", "two", "from"), STOPC("p", "c"), RELEASE, *expect(0, 2)],
}


def main():
    assert len({n[:24] for n in CASES}) == len(CASES) and max(map(len, CASES)) <= 24
    out = os.path.join(ROOT, "cases", "scenario-suppressed-dead-letters.jsonl")
    with open(out, "w", encoding="ascii") as f:
        for name, steps in CASES.items():
            scenario = {"system": "sys", "steps": steps}
            f.write(json.dumps({"name": name, "args": ["scenario"], "stdin": json.dumps(scenario, ensure_ascii=True)}, ensure_ascii=True) + "\n")
    print(f"wrote {len(CASES)} scenarios to {os.path.relpath(out, ROOT)}")


if __name__ == "__main__":
    main()
