"""AC-UTIL-019: the API markers of Pekko, as recorded in the evidence table, are what the Rust sources declare.

Each row names a declaration of crates/rakka-actor/src and its treatment: `hidden` (Pekko's internal API), `public`
(documented), `closed` (`@DoNotInherit`: a struct or enum, never a trait) or `may-change` (`@ApiMayChange`)."""
import csv, os

TABLE = "docs/evidence/api-markers-util-019.tsv"
SOURCES = "crates/rakka-actor/src"


def problems(root):
    """One message per row of the table that the sources do not satisfy."""
    found = []
    with open(os.path.join(root, TABLE), encoding="utf-8", newline="") as table:
        for row in csv.DictReader(table, delimiter="\t", quoting=csv.QUOTE_NONE):
            where = f"{row['source']}: `{row['declaration']}`"
            with open(os.path.join(root, SOURCES, row["source"]), encoding="utf-8") as source:
                lines = [line.strip() for line in source]
            at = [n for n, line in enumerate(lines) if line.startswith(row["declaration"])]
            if len(at) != 1:
                found.append(f"{where} is declared {len(at)} times, expected once")
                continue
            start = at[0]
            while start > 0 and lines[start - 1].startswith(("#[", "//")):
                start -= 1
            preamble = lines[start:at[0]]
            hidden = "#[doc(hidden)]" in preamble
            treatment = row["treatment"]
            if treatment not in ("hidden", "public", "closed", "may-change"):
                found.append(f"{where} has the unknown treatment {treatment!r}")
            elif hidden != (treatment == "hidden"):
                found.append(f"{where} is {treatment} but {'is' if hidden else 'is not'} #[doc(hidden)]")
            if treatment == "closed" and not row["declaration"].startswith(("pub struct ", "pub enum ")):
                found.append(f"{where} is closed but is not a struct or an enum")
            if treatment == "may-change" and not any("May change" in line for line in preamble):
                found.append(f"{where} is may-change but its documentation does not say `May change`")
    return found
