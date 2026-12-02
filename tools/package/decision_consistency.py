"""Consistency between decisions (docs/decisions/register.tsv), inventory rows and code comments. Used by check.py.

A decision is answered when its status is accepted, accepted_with_changes or rejected; anything else (proposed, blocking) is unanswered.
Rules, each keyed by (decision id, rule):
  provisional-claim: text of an unanswered decision says it is implemented provisionally, i.e. a divergence nobody authorized,
      unless that clause or the next one says the code follows Pekko and nothing differs. The word "provisional" alone is fine.
  accepted-claim: an unanswered id is directly followed by accepted/adopted wording ("Q-X-1 (aceptada"). A plain reference is fine.
  done-depends: an inventory row `done` carries the open-question marker `Q: <id>` of an unanswered decision (AGENTS.md: an open Q
      keeps the row partial). A `done` row that merely cites a proposal, e.g. to say Pekko's semantics are kept, is fine.
  unknown-id-in-code: a decision id in crates/** that the register does not define.
Known violations are listed in docs/decisions/consistency-baseline.tsv, a TEMPORARY exception that is NOT an approved decision.
Each entry matches exactly one occurrence: decision id + location + rule + hash of the normalized offending clause, with the audit
finding it is linked to; no wildcards. A second occurrence, a different location or a reworded clause under the same id is new
and fails; an entry whose violation disappeared is stale and fails. Additions need explicit Owner authorization; removal only
through verified corrections."""
import csv, glob, hashlib, os, re, collections
from contract_decisions import ALIASES, DECISION_ID

BASELINE = "docs/decisions/consistency-baseline.tsv"
ANSWERED = ("accepted", "accepted_with_changes", "rejected")
PROVISIONAL = re.compile(r"implementad[ao]s? provisionalmente|implemented provisionally|provisionally implemented", re.I)
FOLLOWS_PEKKO = re.compile(r"sigue(?:n)? (?:a )?pekko|follows pekko|igual que pekko|nada difiere|no difiere|sin diferencia|nothing differs|no divergence", re.I)
ACCEPTED_NEXT = r"\W{0,3}(?:aceptad[ao]s?|adoptad[ao]s?|accepted|adopted)\b"
OPEN_QUESTION = re.compile(r"\bQ:\s*((?:" + DECISION_ID.pattern + r")(?:[\s,;y]+" + DECISION_ID.pattern + r")*)")
CLAUSE_SPLIT = re.compile(r"(?<=[.;:])\s+|\n")
BASELINE_COLUMNS = ["decision_id", "location", "rule", "clause_hash", "finding", "reason"]
Report = collections.namedtuple("Report", "new known stale malformed")


def clause_hash(clause):
    return hashlib.sha256(" ".join(clause.split()).encode("utf-8")).hexdigest()[:12]


def _rows(path):
    if not os.path.isfile(path): return []
    csv.field_size_limit(10**9)
    lines = [l for l in open(path, encoding="utf-8", newline="").read().splitlines() if not l.startswith("# ")]
    return list(csv.reader(lines, delimiter="\t", quoting=csv.QUOTE_NONE))[1:]


def _clause_violations(text, unanswered, where, own_id=None):
    """Yield (id, rule, location, clause) for the claims in text. own_id attributes the claims of a register row to its decision."""
    clauses = [c for c in CLAUSE_SPLIT.split(text) if c]
    for n, clause in enumerate(clauses):
        if PROVISIONAL.search(clause) and not FOLLOWS_PEKKO.search(clause + " " + (clauses[n + 1] if n + 1 < len(clauses) else "")):
            for q in ([own_id] if own_id else sorted(set(DECISION_ID.findall(clause)))):
                if q in unanswered: yield q, "provisional-claim", where, clause
        for q in set(DECISION_ID.findall(clause)):
            if q in unanswered and re.search(re.escape(q) + ACCEPTED_NEXT, clause, re.I): yield q, "accepted-claim", where, clause


def problems(root):
    join = lambda *p: os.path.join(root, *p)
    register = {x[0]: x for x in _rows(join("docs/decisions/register.tsv"))}
    unanswered = {i for i, x in register.items() if x[2] not in ANSWERED + ("group",)}
    found = collections.OrderedDict()
    def add(q, rule, where, clause): found[(q, where, rule, clause_hash(clause))] = " ".join(clause.split())[:80]
    for i, x in register.items():
        if i in unanswered:
            for q, rule, where, clause in _clause_violations("\n".join(x[1:2] + x[3:]), unanswered, f"docs/decisions/register.tsv#{i}", own_id=i): add(q, rule, where, clause)
    for table in ("docs/inventory/actor-classic.tsv", "docs/inventory/actor-typed.tsv"):
        for x in _rows(join(table)):
            if len(x) < 14: continue
            for q, rule, where, clause in _clause_violations(x[13], unanswered, f"{os.path.basename(table)}#{x[0]}.notes"): add(q, rule, where, clause)
            if x[11] == "done":
                for marker in OPEN_QUESTION.findall(x[13]):
                    for q in DECISION_ID.findall(marker):
                        if q in unanswered: add(q, "done-depends", f"{os.path.basename(table)}#{x[0]}.notes", f"Q: {q}")
    for path in glob.glob(join("crates", "**", "*.rs"), recursive=True):
        rel = os.path.relpath(path, root)
        text = open(path, encoding="utf-8").read()
        for q in set(DECISION_ID.findall(text)):
            if q not in register and q not in ALIASES: add(q, "unknown-id-in-code", rel, q)
        for q, rule, where, clause in _clause_violations(text, unanswered, rel): add(q, rule, where, clause)
    baseline, malformed = collections.OrderedDict(), []
    for x in _rows(join(BASELINE)):
        entry = dict(zip(BASELINE_COLUMNS, x + [""] * len(BASELINE_COLUMNS)))
        key = (entry["decision_id"], entry["location"], entry["rule"], entry["clause_hash"])
        name = " ".join(key[:3])
        if len(x) != len(BASELINE_COLUMNS) or not all(v.strip() for v in x): malformed.append(f"{BASELINE}: {name} has a missing or empty field")
        if any("*" in v for v in x): malformed.append(f"{BASELINE}: {name} uses a wildcard")
        if key in baseline: malformed.append(f"{BASELINE}: duplicate entry {name}")
        baseline[key] = True
    fmt = lambda key, snippet="": f"{key[0]}\t{key[2]} | {key[1]} | {key[3]} {snippet}".rstrip()
    new = [fmt(k, s) for k, s in found.items() if k not in baseline]
    known = [fmt(k, s) for k, s in found.items() if k in baseline]
    stale = [fmt(k) for k in baseline if k not in found]
    return Report(new, known, stale, malformed)
