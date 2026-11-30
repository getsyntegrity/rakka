"""Rows the Owner closed without own implementation: the marker their note carries and how to recognise them."""
import os
import re

REMOVED = "ELIMINADO EN 2.0.0"
EQUIVALENCE = "EQUIVALENCIA DOCUMENTADA"
MARKER = re.compile(r"SIN IMPLEMENTACIÓN PROPIA: (%s|%s) \((Q-(?:T-)?[A-Z]+-\d+), aceptada\)" % (re.escape(REMOVED), EQUIVALENCE))


def marker(row):
    """(reason, decision id) written in the row's note, or None."""
    found = MARKER.search(row["notes"])
    return (found.group(1), found.group(2)) if found else None


def closed_without_implementation(row):
    return row["impl"] == "done" and marker(row) is not None


# Rows verified as removed in Pekko 2.0.0 (Owner instruction of 2026-11-29): inside the denominator, never done.
REMOVED_UPSTREAM = "removed_upstream"
UNASSIGNED_REMOVED = "(retirada en upstream)"
REMOVAL_MARKER = re.compile(r"RETIRADA EN UPSTREAM 2\.0\.0 \(verificada contra upstream; instrucción del Owner 2026-11-29\): "
                            r"evidencia ([\w./\-]+):(\d+(?:[,-]\d+)*)")


def removed_upstream(row):
    return row["impl"] == REMOVED_UPSTREAM


def removal_evidence_problem(row, upstream):
    """Why the file and lines the removal marker cites are not in the `upstream` checkout, or None."""
    path, lines = REMOVAL_MARKER.search(row["notes"]).groups()
    file = os.path.join(upstream, path)
    if not os.path.isfile(file):
        return f"{path} does not exist in upstream/pekko"
    with open(file, "rb") as source:
        count = sum(1 for _ in source)
    beyond = [int(n) for n in re.split(r"[,-]", lines) if not 0 < int(n) <= count]
    return f"{path}:{beyond[0]} does not exist in upstream/pekko" if beyond else None
