#!/usr/bin/env python3
"""Deterministic selector of candidate slices, by functional contract (inventory row). Read-only, standard library, no network.

  python3.12 tools/package/select_slices.py [--root DIR] [--active FILE] [--max-rows N] [--unit-deps strict|advisory] [--json] [--explain ROW]

Inputs: docs/inventory/actor-{classic,typed}.tsv, docs/unit-rows.tsv, docs/contract-map.tsv, docs/decisions/register.tsv,
docs/unit-plan.md (units, waves, declared unit dependencies, via unit_plan.py). `--active FILE` lists the rows of the slices in
flight (one id per line; an unknown id is an error); open PRs are never queried.

A row is selectable when ALL hold (a failing row is reported with every reason, in this order):
  1. impl is neither `done` nor `removed_upstream`.
  2. Every Q-id of its `decisions` column in docs/contract-map.tsv is accepted / accepted_with_changes / rejected / group in the
     register. proposed, blocking, or an id missing from the register is open.
  3. Its dependencies are satisfied, read conservatively. The absence of an open decision never implies this.
     Row level, from `depends_on` (a decomposed parent means all its children): each depended-on row must be `done`. A
     dependency that is pending, partial, removed_upstream or absent from the inventory is NOT satisfied, and neither is one that
     is merely selectable. A row that depends on itself is NOT satisfied. The only exception is a cycle: rows of the same
     strongly connected set (among not-done rows, 2 or more members) are selectable only TOGETHER, as one indivisible slice, and
     only if every member passes all the other criteria and every dependency outside the set is done; otherwise every member is
     excluded (`cycle_member_excluded:<row>`). A set larger than --max-rows is excluded (`cycle_too_large`).
     Any `depends_on` token (split on , and ;) that is not `-` and not a bare row id (module prefix such as AC-CELL, wildcard,
     Q-id, parenthetical) is reported as `unparsed_dependency:<token>` and the row is excluded: it is never read as satisfied.
     Unit level (--unit-deps strict, the default): every unit declared in docs/unit-plan.md as a dependency of the row's unit
     must have all its rows done or removed_upstream. `advisory` skips this check; making it the default is an Owner decision.
  4. The inventory `evidence` has a `path:line` citation and the contract document named in the contract map exists.
  5. The row is not in the --active file.
Selectable rows are grouped by unit (docs/unit-plan.md execution order) and module into candidate slices of at most --max-rows
rows (default 3). Whether a slice fits 400 changed lines is a HUMAN check: the inventory declares no size hint.
`--explain ROW` prints every reason a row is excluded, or its dependency state when it is selectable.
Same inputs give byte-identical output (everything sorted, no timestamps).
"""
import argparse, collections, importlib, json, os, re, sys

CLOSED = ("done", "removed_upstream")
SATISFYING_STATUS = ("accepted", "accepted_with_changes", "rejected", "group")
CITATION = re.compile(r"[\w./$-]+\.\w+:\d+")
DECISION_ID = re.compile(r"Q-(?:T-)?[A-Z]+-\d+")
SCHEMA = 1
DEFAULT_MAX_ROWS = 3
SIZE_CHECK = "the 400-line fit is a human check"


def load_unit_plan(root):
    os.environ["RAKKA_PACKAGE_ROOT"] = root
    sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
    return importlib.import_module("unit_plan")


def strongly_connected_sets(graph):
    """Tarjan, iterative; `graph` maps node -> sorted successors. Returns the sets as sorted lists."""
    index, low, on_stack, stack, found = {}, {}, set(), [], []
    for start in sorted(graph):
        if start in index:
            continue
        index[start] = low[start] = len(index)
        stack.append(start); on_stack.add(start)
        work = [(start, iter(graph[start]))]
        while work:
            node, successors = work[-1]
            for nxt in successors:
                if nxt not in index:
                    index[nxt] = low[nxt] = len(index)
                    stack.append(nxt); on_stack.add(nxt)
                    work.append((nxt, iter(graph[nxt])))
                    break
                if nxt in on_stack:
                    low[node] = min(low[node], index[nxt])
            else:
                work.pop()
                if work:
                    low[work[-1][0]] = min(low[work[-1][0]], low[node])
                if low[node] == index[node]:
                    members = []
                    while not members or members[-1] != node:
                        members.append(stack.pop()); on_stack.discard(members[-1])
                    found.append(sorted(members))
    return found


def select(root, active, max_rows, unit_deps):
    plan = load_unit_plan(root)
    with open(plan.PLAN, encoding="utf-8") as plan_file:
        wave, unit_dependencies, _ = plan.load_plan(plan_file.read())
    position = {unit: n for n, unit in enumerate(plan.execution_order(wave, unit_dependencies))}
    inventory, _ = plan.row_edges()
    unit_of = {r["row_id"]: r["unit"] for r in plan.read_tsv("docs/unit-rows.tsv")}
    mapped = {r["row_id"]: r for r in plan.read_tsv("docs/contract-map.tsv")}
    register = {r["id"]: r["status"] for r in plan.read_tsv("docs/decisions/register.tsv")}
    children = collections.defaultdict(list)
    for row_id in inventory:
        if "." in row_id:
            children[row_id.rsplit(".", 1)[0]].append(row_id)
    rows_of_unit = collections.defaultdict(list)
    for row_id, unit in unit_of.items():
        rows_of_unit[unit].append(row_id)
    closed_units = {unit for unit, rows in rows_of_unit.items() if all(inventory.get(r, {}).get("impl") in CLOSED for r in rows)}

    def depended_on(row_id):
        """Row ids referenced by `depends_on` and the tokens that are neither `-` nor a bare row id (never read as satisfied)."""
        found, unparsed = set(), []
        for token in (t.strip() for t in re.split(r"[,;]", inventory[row_id]["depends_on"])):
            if token in ("", "-"):
                continue
            if re.fullmatch(plan.ROW_ID, token):
                found.update(children[token] if token in children else [token])
            else:
                unparsed.append(token)
        return sorted(found), sorted(set(unparsed))

    reasons, dependencies = {}, {}
    for row_id in sorted(inventory):
        row, found, unit = inventory[row_id], [], unit_of.get(row_id)
        if row["impl"] in CLOSED:
            found.append(row["impl"])
        if unit is None:
            found.append("no_unit")
        for decision in sorted({plan.ALIASES.get(q, q) for q in DECISION_ID.findall(mapped.get(row_id, {}).get("decisions", ""))}):
            if register.get(decision) not in SATISFYING_STATUS:
                found.append(f"open_decision:{decision}")
        if not CITATION.search(row["evidence"]):
            found.append("missing_evidence")
        contract_doc = mapped.get(row_id, {}).get("contract_doc", "")
        if not contract_doc or not os.path.isfile(contract_doc):
            found.append("missing_contract_doc")
        if row_id in active:
            found.append("active_overlap")
        if unit_deps == "strict" and unit in unit_dependencies:
            found += [f"unit_dependency_incomplete:{u}" for u in sorted(unit_dependencies[unit]) if u not in closed_units]
        referenced, unparsed = depended_on(row_id)
        dependencies[row_id] = [(dep, "done" if inventory.get(dep, {}).get("impl") == "done" else "unsatisfied") for dep in referenced]
        if row["impl"] not in CLOSED:
            found += [f"unsatisfied_dependency:{dep}" for dep, kind in dependencies[row_id] if kind != "done"]
            found += [f"unparsed_dependency:{token}" for token in unparsed]
        reasons[row_id] = found
    # cycles: strongly connected sets (2+ members) among rows that are not closed; their members depend on each other by design
    open_rows = {r for r in inventory if inventory[r]["impl"] not in CLOSED}
    cycle_of = {}
    for members in strongly_connected_sets({r: [d for d, _ in dependencies[r] if d in open_rows] for r in sorted(open_rows)}):
        if len(members) > 1:
            cycle_of.update({member: members for member in members})
    for row_id, members in cycle_of.items():
        dependencies[row_id] = [(dep, "cycle" if dep in members and dep != row_id else kind) for dep, kind in dependencies[row_id]]
        reasons[row_id] = [x for x in reasons[row_id] if x.split(":", 1)[0] != "unsatisfied_dependency" or (x.split(":", 1)[1] not in members or x.endswith(":" + row_id))]
    for members in sorted({tuple(m) for m in cycle_of.values()}):
        blocked = [m for m in members if reasons[m]]
        for member in members:
            culprit = next((b for b in blocked if b != member), None)
            if culprit:
                reasons[member].append(f"cycle_member_excluded:{culprit}")
            elif not blocked and len(members) > max_rows:
                reasons[member].append("cycle_too_large")
    selectable = sorted(r for r in inventory if not reasons[r])
    atoms, seen = [], set()
    for row_id in selectable:
        if row_id not in seen:
            members = cycle_of.get(row_id, [row_id])
            seen.update(members)
            units = tuple(sorted({unit_of[m] for m in members}, key=position.get))
            atoms.append((position[units[0]], units, members[0][:2], members))
    slices, current = [], None
    for _, units, module, members in sorted(atoms):
        if current is None or (current["units"], current["module"]) != (units, module) or len(current["rows"]) + len(members) > max_rows:
            current = dict(units=units, module=module, rows=[])
            slices.append(current)
        current["rows"] += members
    slices = [dict(id=f"S{n:03d}", unit="+".join(g["units"]), wave=wave[g["units"][0]], module=g["module"],
                   rows=[dict(row=r, evidence=inventory[r]["evidence"], dependencies=[dict(row=d, state=k) for d, k in dependencies[r]])
                         for r in g["rows"]])
              for n, g in enumerate(slices, 1)]
    excluded = {r: reasons[r] for r in sorted(inventory) if reasons[r]}
    counts = collections.Counter(found[0].split(":")[0] for found in excluded.values())
    return dict(schema=SCHEMA, max_rows=max_rows, size_check=SIZE_CHECK, slices=slices, excluded=dict(counts=dict(sorted(counts.items())), rows=excluded),
                states={r: dependencies[r] for r in selectable})


def render_text(result):
    lines = [f"candidate slices: {len(result['slices'])} (max {result['max_rows']} rows each; {result['size_check']})"]
    for s in result["slices"]:
        lines.append(f"slice {s['id']} unit={s['unit']} wave={s['wave']} module={s['module']} rows={len(s['rows'])}")
        for r in s["rows"]:
            deps = ", ".join(f"{d['row']}={d['state']}" for d in r["dependencies"]) or "none"
            lines.append(f"  {r['row']}  evidence: {r['evidence']}  deps: {deps}")
    lines.append("excluded rows by primary reason:")
    lines += [f"  {reason}: {count}" for reason, count in result["excluded"]["counts"].items()]
    return "\n".join(lines) + "\n"


def render_explain(result, row_id):
    reasons = result["excluded"]["rows"].get(row_id)
    if reasons:
        return f"{row_id}: excluded: {', '.join(reasons)}\n"
    return f"{row_id}: selectable (deps: {', '.join(f'{d}={k}' for d, k in result['states'][row_id]) or 'none'})\n"


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--root", default=os.environ.get("RAKKA_PACKAGE_ROOT") or os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..")))
    parser.add_argument("--active", help="file with one active row id per line")
    parser.add_argument("--max-rows", type=int, default=DEFAULT_MAX_ROWS)
    parser.add_argument("--explain", metavar="ROW")
    parser.add_argument("--unit-deps", choices=("strict", "advisory"), default="strict")
    parser.add_argument("--json", action="store_true")
    args = parser.parse_args(argv)
    active = set()
    if args.active:
        with open(args.active, encoding="utf-8") as active_file:
            active = {line.strip() for line in active_file if line.strip()}
    result = select(os.path.abspath(args.root), active, args.max_rows, args.unit_deps)
    known = set(result["excluded"]["rows"]) | set(result["states"])
    unknown = sorted(active - known) + ([args.explain] if args.explain and args.explain not in known else [])
    if unknown:
        print("unknown row id(s): " + ", ".join(unknown), file=sys.stderr)
        return 2
    if args.explain:
        sys.stdout.write(render_explain(result, args.explain))
        return 0
    del result["states"]
    sys.stdout.write(json.dumps(result, indent=1, sort_keys=True) + "\n" if args.json else render_text(result))
    return 0


if __name__ == "__main__":
    sys.exit(main())
