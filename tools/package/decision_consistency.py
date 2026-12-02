"""Consistency between decisions (docs/decisions/register.tsv), inventory rows and code comments. Used by check.py.

A decision is answered when its status is accepted, accepted_with_changes or rejected; anything else (proposed, blocking) is unanswered.
Rules, each keyed by (decision id, rule):
  provisional-claim: text of an unanswered decision says it is implemented provisionally, i.e. a divergence nobody authorized,
      unless that same clause affirmatively says the code follows Pekko (a negated statement does not exempt). The word "provisional" alone is fine.
  accepted-claim: an unanswered id is directly followed by accepted/adopted wording ("Q-X-1 (aceptada"). A plain reference is fine.
  done-affected: a `done` row (or a child of a listed parent row) is in `affected_rows` of an unanswered decision and its notes do not
      say, in an affirmative clause citing that id, that the code follows Pekko.
  done-depends: an inventory row `done` carries the marker `Q: <id>`, `pendiente de <id>` or `bloqueado por <id>` (any case/spacing) of an
      unanswered decision (AGENTS.md: an open Q keeps the row partial). A `done` row that merely cites a proposal is fine.
  unknown-id-in-code: a decision id in crates/** that the register does not define.
Known violations are listed in docs/decisions/consistency-baseline.tsv, a TEMPORARY exception that is NOT an approved decision.
Each entry matches the declared number of occurrences (`occurrences`, normally 1) of one clause: decision id + location + rule + hash of the normalized offending clause, with the audit
finding it is linked to; no wildcards. One occurrence more than declared, a different location or a reworded clause under the same id is new
and fails; an entry whose violation disappeared is stale and fails. Additions need explicit Owner authorization; removal only
through verified corrections."""
import csv, glob, hashlib, os, re, collections, unicodedata
from contract_decisions import ALIASES, DECISION_ID

BASELINE = "docs/decisions/consistency-baseline.tsv"
AUDIT = "docs/decisions/audit-2026-12-02.tsv"
ANSWERED = ("accepted", "accepted_with_changes", "rejected")
IMPLEMENT = r"(?:implement|implant)\w*"
PROVISIONAL = re.compile(rf"\b{IMPLEMENT}(?:\W+\w+){{0,3}}?\W+provisional\w*|provisional\w*(?:\W+\w+){{0,3}}?\W+{IMPLEMENT}|(?:de forma|con caracter) provisional")
NEGATED_PEKKO = re.compile(r"\bno (?:sigue|siguen|follows?)\b|\bnot follows?\b|(?<!no )(?<!nada )(?<!not )difiere(?:n)? de pekko|\bdiffers? from pekko")
FOLLOWS_PEKKO = re.compile(r"\bsigue(?:n)? (?:a )?pekko|\bfollows pekko|\bkeeps pekko|\bigual que pekko|\bnada difiere|\bno difiere|\bnothing differs|\bsin diferencias?\b")
ACCEPTED_NEXT = r"\W{0,3}(?:aceptad[ao]s?|adoptad[ao]s?|accepted|adopted)\b"
IDS = DECISION_ID.pattern
OPEN_QUESTION = re.compile(rf"(?:\bq\s*:|pendiente de|bloquead[ao] por|blocked by|pending on)\s*((?:{IDS})(?:[\s,;y]+(?:{IDS}))*)", re.I)
CLAUSE_SPLIT = re.compile(r"(?<=[.;])\s+")
BASELINE_COLUMNS = ["decision_id", "location", "rule", "clause_hash", "occurrences", "finding", "authorization", "reason"]
Report = collections.namedtuple("Report", "new known stale malformed debt")


def normalize(text):
    """Accents stripped, casefolded, hyphenated line breaks joined, any whitespace (including newlines) collapsed to one space."""
    text = re.sub(r"-\s*\n\s*(?://+[/!]?\s*)?(?=[^\W\d_])", "", text)
    text = re.sub(r"\n\s*//+[/!]?", " ", text)
    text = "".join(c for c in unicodedata.normalize("NFKD", text) if not unicodedata.combining(c))
    return re.sub(r"(\bq(?:-t)?-[a-z]+-)\s+(?=\d)", r"\1", " ".join(text.casefold().split()))


def clause_hash(clause):
    return hashlib.sha256(normalize(clause).rstrip(" .;").encode("utf-8")).hexdigest()[:12]


def _rows(path):
    if not os.path.isfile(path): return []
    csv.field_size_limit(10**9)
    lines = [l for l in open(path, encoding="utf-8", newline="").read().splitlines() if not l.startswith("# ")]
    return list(csv.reader(lines, delimiter="\t", quoting=csv.QUOTE_NONE))[1:]


def _follows_pekko(clause):
    return FOLLOWS_PEKKO.search(clause) is not None and NEGATED_PEKKO.search(clause) is None


def _clause_violations(text, unanswered, where, own_id=None):
    """Yield (id, rule, location, clause) for the claims in text. own_id attributes the claims of a register row to its decision."""
    for clause in CLAUSE_SPLIT.split(normalize(text)):
        ids = sorted({q.upper() for q in re.findall(IDS, clause, re.I)})
        if PROVISIONAL.search(clause) and not _follows_pekko(clause):
            for q in ([own_id] if own_id else ids):
                if q in unanswered: yield q, "provisional-claim", where, clause
        for q in ids:
            if q in unanswered and re.search(re.escape(q.casefold()) + ACCEPTED_NEXT, clause): yield q, "accepted-claim", where, clause


def _affected(register, unanswered, row_id):
    """Unanswered decisions whose affected_rows list the row or one of its parent rows."""
    parents = {row_id.rsplit(".", 1)[0]} if "." in row_id else set()
    for q in unanswered:
        listed = {t.strip() for t in re.split(r"[;,]", register[q][4]) if t.strip()}
        if row_id in listed or parents & listed: yield q


def problems(root):
    join = lambda *p: os.path.join(root, *p)
    register = {x[0]: x for x in _rows(join("docs/decisions/register.tsv")) if len(x) >= 5}
    unanswered = {i for i, x in register.items() if x[2] not in ANSWERED + ("group",)}
    found = collections.OrderedDict()   # key -> [number of occurrences, snippet]
    def add(q, rule, where, clause): found.setdefault((q, where, rule, clause_hash(clause)), [0, normalize(clause)[:80]])[0] += 1
    for i, x in register.items():
        if i in unanswered:
            for q, rule, where, clause in _clause_violations(". ".join(x[1:2] + x[3:]), unanswered, f"docs/decisions/register.tsv#{i}", own_id=i): add(q, rule, where, clause)
    for table in ("docs/inventory/actor-classic.tsv", "docs/inventory/actor-typed.tsv"):
        for x in _rows(join(table)):
            if len(x) < 14: continue
            where = f"{os.path.basename(table)}#{x[0]}.notes"
            for q, rule, w, clause in _clause_violations(x[13], unanswered, where): add(q, rule, w, clause)
            if x[11] != "done": continue
            for marker in OPEN_QUESTION.findall(x[13]):
                for q in re.findall(IDS, marker, re.I):
                    if q.upper() in unanswered: add(q.upper(), "done-depends", where, f"open question {q.upper()}")
            for q in _affected(register, unanswered, x[0]):
                keeps = any(q.casefold() in c and _follows_pekko(c) for c in CLAUSE_SPLIT.split(normalize(x[13])))
                if not keeps: add(q, "done-affected", where, f"affected row {x[0]}")
    for path in glob.glob(join("crates", "**", "*.rs"), recursive=True):
        rel = os.path.relpath(path, root)
        text = open(path, encoding="utf-8").read()
        for q in set(DECISION_ID.findall(text)):
            if q not in register and q not in ALIASES: add(q, "unknown-id-in-code", rel, q)
        for q, rule, where, clause in _clause_violations(text, unanswered, rel): add(q, rule, where, clause)
    audited = {x[0] for x in _rows(join(AUDIT))}
    baseline, malformed = collections.OrderedDict(), []
    for x in _rows(join(BASELINE)):
        entry = dict(zip(BASELINE_COLUMNS, x + [""] * len(BASELINE_COLUMNS)))
        key = (entry["decision_id"], entry["location"], entry["rule"], entry["clause_hash"])
        name = " ".join(key[:3])
        if len(x) != len(BASELINE_COLUMNS) or not all(v.strip() for v in x): malformed.append(f"{BASELINE}: {name} has a missing or empty field")
        if any("*" in v for v in x): malformed.append(f"{BASELINE}: {name} uses a wildcard")
        if entry["authorization"] not in ("authorized-2026-12-02", "temporary-debt-2026-12-02"): malformed.append(f"{BASELINE}: {name} authorization must be authorized-2026-12-02 or temporary-debt-2026-12-02")
        if entry["finding"] != f"audit-2026-12-02:{entry['decision_id']}" or entry["decision_id"] not in audited:
            malformed.append(f"{BASELINE}: {name} finding {entry['finding']!r} does not resolve to a row of {AUDIT}")
        if key in baseline: malformed.append(f"{BASELINE}: duplicate entry {name}")
        if not entry["occurrences"].isdigit() or int(entry["occurrences"]) < 1: malformed.append(f"{BASELINE}: {name} occurrences must be a positive integer")
        baseline[key] = (entry["authorization"], int(entry["occurrences"]) if entry["occurrences"].isdigit() else 0)
    fmt = lambda key, snippet="": f"{key[0]}\t{key[2]} | {key[1]} | {key[3]} {snippet}".rstrip()
    allowed = lambda k: baseline.get(k, ("", 0))[1]
    new = [fmt(k, snippet) + (f" [occurrence {n} of {n}, baselined {allowed(k)}]" if allowed(k) else "") for k, (n, snippet) in found.items() if n > allowed(k)]
    known = [fmt(k, snippet) for k, (n, snippet) in found.items() for _ in range(min(n, allowed(k)))]
    stale = [fmt(k) + f" [baselined {allowed(k)}, found {found.get(k, [0])[0]}]" for k in baseline if found.get(k, [0])[0] < allowed(k)]
    debt = [fmt(k) for k in baseline if k in found and baseline[k][0].startswith("temporary-debt")]
    return Report(new, known, stale, malformed, debt)
