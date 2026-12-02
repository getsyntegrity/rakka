#!/usr/bin/env python3
"""Deterministic selector of candidate slices, by functional contract (inventory row). Read-only, standard library, no network.

  python3.12 tools/package/select_slices.py [--root DIR] [--active FILE] [--unit-deps strict|advisory] [--json]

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
     is merely selectable or part of a dependency cycle (cycles are handled in a later change: such rows stay excluded).
     Any `depends_on` token (split on , and ;) that is not `-` and not a bare row id (module prefix such as AC-CELL, wildcard,
     Q-id, parenthetical) is reported as `unparsed_dependency:<token>` and the row is excluded: it is never read as satisfied.
     Unit level (--unit-deps strict, the default): every unit declared in docs/unit-plan.md as a dependency of the row's unit
     must have all its rows done or removed_upstream. `advisory` skips this check; making it the default is an Owner decision.
  4. The inventory `evidence` has a `path:line` citation and the contract document named in the contract map exists.
  5. The row is not in the --active file.
Selectable rows are grouped by unit (docs/unit-plan.md execution order) and module into candidate slices. Whether a slice fits
400 changed lines is a HUMAN check: the inventory declares no size hint.
Same inputs give byte-identical output (everything sorted, no timestamps).
"""
import argparse, collections, importlib, json, os, re, sys

CLOSED = ("done", "removed_upstream")
SATISFYING_STATUS = ("accepted", "accepted_with_changes", "rejected", "group")
CITATION = re.compile(r"[\w./$-]+\.\w+:\d+")
DECISION_ID = re.compile(r"Q-(?:T-)?[A-Z]+-\d+")
SCHEMA = 1
SIZE_CHECK = "the 400-line fit is a human check"


def load_unit_plan(root):
    os.environ["RAKKA_PACKAGE_ROOT"] = root
    sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
    return importlib.import_module("unit_plan")


def select(root, active, unit_deps):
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
        found.discard(row_id)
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
    selectable = sorted(r for r in inventory if not reasons[r])
    groups = collections.defaultdict(list)
    for row_id in selectable:
        groups[(position[unit_of[row_id]], unit_of[row_id], row_id[:2])].append(row_id)
    slices = [dict(id=f"S{n:03d}", unit=unit, wave=wave[unit], module=module,
                   rows=[dict(row=r, evidence=inventory[r]["evidence"], dependencies=[dict(row=d, state=k) for d, k in dependencies[r]])
                         for r in rows])
              for n, ((_, unit, module), rows) in enumerate(sorted(groups.items()), 1)]
    excluded = {r: reasons[r] for r in sorted(inventory) if reasons[r]}
    counts = collections.Counter(found[0].split(":")[0] for found in excluded.values())
    return dict(schema=SCHEMA, size_check=SIZE_CHECK, slices=slices, excluded=dict(counts=dict(sorted(counts.items())), rows=excluded))


def render_text(result):
    lines = [f"candidate slices: {len(result['slices'])} ({result['size_check']})"]
    for s in result["slices"]:
        lines.append(f"slice {s['id']} unit={s['unit']} wave={s['wave']} module={s['module']} rows={len(s['rows'])}")
        for r in s["rows"]:
            deps = ", ".join(f"{d['row']}={d['state']}" for d in r["dependencies"]) or "none"
            lines.append(f"  {r['row']}  evidence: {r['evidence']}  deps: {deps}")
    lines.append("excluded rows by primary reason:")
    lines += [f"  {reason}: {count}" for reason, count in result["excluded"]["counts"].items()]
    return "\n".join(lines) + "\n"


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--root", default=os.environ.get("RAKKA_PACKAGE_ROOT") or os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..")))
    parser.add_argument("--active", help="file with one active row id per line")
    parser.add_argument("--unit-deps", choices=("strict", "advisory"), default="strict")
    parser.add_argument("--json", action="store_true")
    args = parser.parse_args(argv)
    active = set()
    if args.active:
        with open(args.active, encoding="utf-8") as active_file:
            active = {line.strip() for line in active_file if line.strip()}
    result = select(os.path.abspath(args.root), active, args.unit_deps)
    unknown = sorted(active - set(result["excluded"]["rows"]) - {r["row"] for s in result["slices"] for r in s["rows"]})
    if unknown:
        print("unknown row id(s): " + ", ".join(unknown), file=sys.stderr)
        return 2
    sys.stdout.write(json.dumps(result, indent=1, sort_keys=True) + "\n" if args.json else render_text(result))
    return 0


if __name__ == "__main__":
    sys.exit(main())
