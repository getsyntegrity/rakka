"""Shared replay logic: runs `rust-anything app replay` and applies the versioned NOT_APPLICABLE list.

An out-of-domain case (cases/not-applicable.tsv, decision Q-X-17) is neither skipped nor counted as a pass:
it must (1) diverge in the replay, because the Rust harness does not produce Pekko's output, and (2) be rejected
by the harness with an explicit error (exit 2, stdout empty, stderr naming the domain), never decoded lossily.

A second, separate category is NA:Q-CFG-30 (decision Q-CFG-30): a divergence that is only the JDK 17 bug in
`Double.toString`, recognised by its signature (na_q_cfg_30.py), never by case id. It is reported apart and is
neither a pass nor a divergence.

A third one is the approved difference (cases/approved-differences.tsv): a case, listed by id with its decision, where
Rakka must print exactly the listed text instead of Pekko's. The case runs and its recording stays; any other output
diverges, and a mark on a case that does not need it fails. Reported apart.
"""
import contextlib, csv, dataclasses, fcntl, hashlib, json, os, re, shutil, subprocess, time

import na_q_cfg_30

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
REPORT = os.path.join(ROOT, "rust", "app-cases", "replay-report.md")
NA_FILE = os.path.join(ROOT, "cases", "not-applicable.tsv")
SUMMARY = re.compile(r"(\d+)/(\d+) cases passed")
REJECTION = "outside the API domain"


def load_not_applicable():
    with open(NA_FILE, encoding="utf-8", newline="") as fh:
        rows = list(csv.DictReader(fh, delimiter="\t", quoting=csv.QUOTE_NONE))
    for r in rows:
        assert r["case"] and r["reason"] and r["decision"] and r["link"] and len(r["case"]) <= 24, f"{NA_FILE}: incomplete row {r}"
    return rows_by_case(NA_FILE, rows)


def rows_by_case(path, rows):
    """-> {case: row}; a case listed twice is an error, never silently the last row."""
    by_case = {}
    for r in rows:
        assert r["case"] not in by_case, f"{path}: {r['case']} is listed twice"
        by_case[r["case"]] = r
    return by_case


@dataclasses.dataclass
class ReplayResult:
    """Everything one replay produced, taken from that replay alone: the count and the divergent cases from its own process output
    (`rust-anything app replay --json`), and the report it wrote, read while no other replay of the checkout could overwrite it."""
    returncode: int
    passed: object      # None when the output is incomplete or contradicts the tool's contract (a harness error)
    total: object
    failures: list      # names of the divergent cases
    report_text: object # the report of this replay, or None
    stdout: str
    stderr: str
    problem: object = None   # why the output was rejected, or None


REPLAY_DEADLINE_ENV = "RAKKA_REPLAY_DEADLINE"    # absolute epoch seconds: the end of the budget of the run that started this process
EXIT_BUDGET_EXHAUSTED = 75                       # EX_TEMPFAIL: the budget ended while waiting for the replay lock; nothing ran


class ReplayLockTimeout(Exception):
    """The budget of the run ended while another replay of this checkout held the lock."""


def replay_deadline():
    try:
        return float(os.environ[REPLAY_DEADLINE_ENV])
    except (KeyError, ValueError):
        return None


@contextlib.contextmanager
def replay_lock():
    """One replay at a time per checkout: `rust-anything app replay` always writes rust/app-cases/replay-report.md.
    Waiting for the lock consumes the budget of the run (REPLAY_DEADLINE_ENV): when it is spent, ReplayLockTimeout; a free lock is
    taken even after the deadline (only the wait is bounded)."""
    lock_directory = os.path.join(ROOT, ".gates")
    os.makedirs(lock_directory, exist_ok=True)
    deadline = replay_deadline()
    with open(os.path.join(lock_directory, "replay.lock"), "w") as lock_file:
        while True:
            try:
                fcntl.flock(lock_file, fcntl.LOCK_EX | (fcntl.LOCK_NB if deadline is not None else 0))
                break
            except BlockingIOError:
                if time.time() >= deadline:
                    raise ReplayLockTimeout("the run budget ended while waiting for the replay lock") from None
                time.sleep(0.05)
        try:
            yield
        finally:
            fcntl.flock(lock_file, fcntl.LOCK_UN)


PUBLISHED_BINARIES_KEPT = 20


@contextlib.contextmanager
def build_lock():
    """One build of the parity binary at a time per checkout, from the build until its immutable copy has been published."""
    lock_directory = os.path.join(ROOT, ".gates")
    os.makedirs(lock_directory, exist_ok=True)
    with open(os.path.join(lock_directory, "build.lock"), "w") as lock_file:
        fcntl.flock(lock_file, fcntl.LOCK_EX)
        try:
            yield
        finally:
            fcntl.flock(lock_file, fcntl.LOCK_UN)


IN_USE_MARKER = ".in-use"
BINARY_STORE_LOCK = ".registry.lock"


class LeasedPath(str):
    """The path of a published binary copy that carries its lease: while the lease is held (a shared `flock` on `<copy>/.in-use`), no publication
    prunes the copy. It is released explicitly, on exit of `holding(...)`, or by the OS when the process dies (SIGKILL included)."""

    def __new__(cls, path, descriptor):
        instance = super().__new__(cls, path)
        instance._descriptor = descriptor
        return instance

    def release(self):
        descriptor, self._descriptor = self._descriptor, None
        if descriptor is not None:
            try:
                os.close(descriptor)       # closing the descriptor releases the lock
            except OSError:
                pass


def release_lease(path):
    """Ends one consumer's use of a copy (a plain str, or an already released lease, is a no-op)."""
    release = getattr(path, "release", None)
    if release is not None:
        release()


@contextlib.contextmanager
def holding(path):
    """Keeps a published copy protected for the whole block: normal exit, error and cancellation all release it."""
    try:
        yield path
    finally:
        release_lease(path)


@contextlib.contextmanager
def binary_store_lock(store):
    """Publication, acquisition and pruning of the copies of one store are mutually exclusive: nobody can prune a path between its being obtained and
    its being protected."""
    with open(os.path.join(store, BINARY_STORE_LOCK), "a") as lock_file:
        fcntl.flock(lock_file, fcntl.LOCK_EX)
        try:
            yield
        finally:
            fcntl.flock(lock_file, fcntl.LOCK_UN)


def copy_is_in_use(directory):
    """True while some consumer holds a lease on the copy (a probe for an exclusive lock fails)."""
    descriptor = os.open(os.path.join(directory, IN_USE_MARKER), os.O_RDWR | os.O_CREAT)
    try:
        fcntl.flock(descriptor, fcntl.LOCK_EX | fcntl.LOCK_NB)
        return False
    except BlockingIOError:
        return True
    finally:
        os.close(descriptor)


def prune_locked(store, keep, own=None):
    """Removes the oldest UNUSED copies beyond `keep`; a copy with a lease is never removed and does not count toward the limit. `own` is the copy the
    caller has just published and holds: it counts as one of the `keep` newest and is never removed. Caller holds the store lock."""
    copies = sorted((name for name in os.listdir(store) if re.fullmatch(r"[0-9a-f]{64}", name)),
                    key=lambda name: os.stat(os.path.join(store, name)).st_mtime)
    unused = [name for name in copies if name == own or not copy_is_in_use(os.path.join(store, name))]
    for name in unused[:-keep] if keep else unused:
        if name != own:
            shutil.rmtree(os.path.join(store, name), ignore_errors=True)


def prune_binaries(store, keep):
    with binary_store_lock(store):
        prune_locked(store, keep)


def publish_binary(source_path, store_directory=None, keep=PUBLISHED_BINARIES_KEPT, after_published=None):
    """An immutable, content-addressed copy of a built binary (`<store>/<sha256>/<name>`), returned as a LeasedPath: the copy is protected from
    the moment it is published until the lease is released (`release_lease`, `holding`, or the end of the process), also across processes and
    when several runs share the same copy. A run classifies with this copy, so a later build that overwrites the shared target/ path cannot
    change what it executes, and a later publication cannot prune it. Only the unused copies are limited to the newest `keep`."""
    store = store_directory or os.path.join(ROOT, ".gates", "binaries")
    os.makedirs(store, exist_ok=True)
    with binary_store_lock(store):
        staging = os.path.join(store, f".staging-{os.getpid()}-{os.urandom(4).hex()}.tmp")
        shutil.copy2(source_path, staging)
        digest = hashlib.sha256(read_bytes(staging)).hexdigest()     # of the copy itself, whatever the source became meanwhile
        directory = os.path.join(store, digest)
        target = os.path.join(directory, os.path.basename(source_path))
        if os.path.exists(target):
            os.unlink(staging)
            os.utime(directory)                                      # recently used
        else:
            os.makedirs(directory, exist_ok=True)
            os.replace(staging, target)
        if after_published is not None:      # a test seam: the instant between obtaining the path and protecting it
            after_published()
        descriptor = os.open(os.path.join(directory, IN_USE_MARKER), os.O_RDWR | os.O_CREAT)
        fcntl.flock(descriptor, fcntl.LOCK_SH)                       # protected before any pruner can look at it: still inside the store lock
        prune_locked(store, keep, own=digest)
    return LeasedPath(target, descriptor)


def report_signature():
    """Identity of the report file as it is now (None when absent): a replay that wrote a report changes it."""
    try:
        status = os.stat(REPORT)
    except OSError:
        return None
    return (status.st_mtime_ns, status.st_ino, status.st_size)


def read_report_text():
    try:
        with open(REPORT, encoding="utf-8") as report_file:
            return report_file.read()
    except OSError:
        return None


REPORT_COUNT_LINE = re.compile(r"(?m)^Passed: (\d+)/(\d+)\s*$")


def validate_replay_output(returncode, stdout):
    """-> (passed, total, failure case names, problem). Checks what `rust-anything app replay --json` guarantees (observed on the real tool):
    always the keys passed/total/skipped/failures; passed + skipped + len(failures) == total; every failure has a case name and a
    non-empty list of problems; exit 0 <=> no failures; exit 1 <=> failures. Anything else (a partial or contradictory output, a skipped
    case, another exit code) is rejected: a rejected output is a harness error, never evidence of a clean replay."""
    try:
        payload = json.loads(stdout)
    except ValueError:
        return None, None, [], "the output is not JSON"
    if not isinstance(payload, dict):
        return None, None, [], "the output is not a JSON object"
    missing = [key for key in ("passed", "total", "skipped", "failures") if key not in payload]
    if missing:
        return None, None, [], "missing key(s): " + ", ".join(missing)
    counts = [payload["passed"], payload["total"], payload["skipped"]]
    if any(isinstance(count, bool) or not isinstance(count, int) or count < 0 for count in counts):
        return None, None, [], "passed, total and skipped must be non-negative integers"
    passed, total, skipped = counts
    entries = payload["failures"]
    if not isinstance(entries, list):
        return None, None, [], "failures is not a list"
    cases = []
    for entry in entries:
        if not isinstance(entry, dict) or not isinstance(entry.get("case"), str) or not entry["case"]:
            return None, None, [], "a failure without a case name"
        if not isinstance(entry.get("problems"), list) or not entry["problems"]:
            return None, None, [], f"the failure of {entry['case']} lists no problems"
        cases.append(entry["case"])
    if len(set(cases)) != len(cases):
        return None, None, [], "the same case is listed as failing twice"
    if skipped:
        return None, None, [], f"{skipped} skipped case(s): they give no evidence"
    if passed + len(cases) != total:
        return None, None, [], f"the counts do not add up: passed {passed} + failures {len(cases)} != total {total}"
    if returncode == 0 and cases:
        return None, None, [], "exit code 0 but failures are listed"
    if returncode == 1 and not cases:
        return None, None, [], "exit code 1 but no failure is listed"
    if returncode not in (0, 1):
        return None, None, [], f"exit code {returncode} is not part of the tool's contract"
    return passed, total, cases, None


def report_belongs_to(report_text, passed, total):
    """False when the report states a `Passed: P/T` line that contradicts the counts of the replay that is being classified."""
    stated = REPORT_COUNT_LINE.search(report_text)
    return stated is None or (int(stated.group(1)), int(stated.group(2))) == (passed, total)


def parse_replay_output(completed, report_text):
    passed, total, failures, problem = validate_replay_output(completed.returncode, completed.stdout)
    if problem is None and report_text is not None and not report_belongs_to(report_text, passed, total):
        report_text = None
    if problem is not None:
        report_text = None       # a rejected replay publishes nothing
    return ReplayResult(completed.returncode, passed, total, failures, report_text, completed.stdout, completed.stderr, problem)


@dataclasses.dataclass
class DivergenceConfirmation:
    confirmed: bool
    reason: str
    report_text: object = None


def confirm_applicable_divergence(mutant_binary, case, timeout=120):
    """Proves, with the real tool on this one case, that the full replay would also classify `case` as an APPLICABLE divergence for this binary:
    the case is not NOT_APPLICABLE, the single-case replay (`rust-anything app replay --case`, validated like any replay) fails it, and its
    difference is not just the NA:Q-CFG-30 signature. Anything else is not a kill: the caller must run the full replay."""
    if case in load_not_applicable():
        return DivergenceConfirmation(False, "the case is listed as not applicable")
    try:
        result = run_replay(mutant_binary, timeout, case=case)
    except subprocess.TimeoutExpired:
        return DivergenceConfirmation(False, "the single-case replay timed out")
    if result.passed is None:
        return DivergenceConfirmation(False, f"the single-case replay output was rejected: {result.problem}")
    if result.failures != [case]:
        return DivergenceConfirmation(False, "the single-case replay passes this case: the full replay would not fail it")
    mark = load_approved_differences().get(case)
    if mark and is_approved_output(mutant_binary, case, mark):
        return DivergenceConfirmation(False, "the output is the approved difference, which is not an applicable divergence")
    recorded, produced = case_outputs(mutant_binary, case)
    if na_q_cfg_30.is_q_cfg_30(recorded, produced):
        return DivergenceConfirmation(False, "the difference is only the NA:Q-CFG-30 signature, which is not an applicable divergence")
    return DivergenceConfirmation(True, "confirmed by a single-case replay", result.report_text)


def run_replay(binary, timeout, case=None):
    """Runs the recorded replay of `binary` and returns its own evidence. The lock spans from the start of the replay to the reading
    of its report, so the report a caller publishes is always the report of the replay it classified."""
    if any(character.isspace() for character in binary):
        # `rust-anything app replay --build` takes ONE command-line string and would split such a path: refuse before running anything
        return ReplayResult(2, None, None, [], None, "", "", "the binary path contains whitespace: `rust-anything app replay --build` "
                                                          "takes one command-line string and would split it")
    with replay_lock():
        signature_before = report_signature()
        command = ["rust-anything", "app", "replay", ROOT, "--build", binary, "--json"] + (["--case", case] if case else [])
        completed = subprocess.run(command, stdin=subprocess.DEVNULL, capture_output=True, text=True, timeout=timeout)
        # an earlier replay's report is never published: it counts only if this replay wrote (changed) the file
        report_text = read_report_text() if report_signature() != signature_before else None
    return parse_replay_output(completed, report_text)


def read_bytes(path):
    with open(path, "rb") as source_file:
        return source_file.read()


def load_approved_differences():
    """-> {case: row} of cases/approved-differences.tsv (next to the NOT_APPLICABLE list); empty when there is none."""
    path = os.path.join(os.path.dirname(NA_FILE), "approved-differences.tsv")
    if not os.path.isfile(path):
        return {}
    with open(path, encoding="utf-8", newline="") as fh:
        rows = list(csv.DictReader(fh, delimiter="\t", quoting=csv.QUOTE_NONE))
    for r in rows:
        assert r["case"] and r["decision"] and r["link"] and r["expected_stdout"], f"{path}: incomplete row {r}"
    marks = rows_by_case(path, rows)
    both = sorted(marks.keys() & load_not_applicable().keys()) if marks else []
    assert not both, f"{path}: also listed as not applicable: {', '.join(both)}"
    return marks


def run_recording(binary, base):
    """Runs `binary` as the recording at `base` says: arguments, stdin and the environment it adds."""
    import tomllib
    with open(base + ".toml", "rb") as recording_file:
        recording = tomllib.load(recording_file)
    environment = {**os.environ, **recording.get("env", {}).get("add", {})}
    run = subprocess.run([binary, *recording["args"]], input=read_bytes(base + ".stdin"), env=environment, capture_output=True, timeout=60)
    return recording, run


def is_approved_output(binary, case, mark, cases_dir=None):
    """True only when `binary` ends as the recording did, writes the recorded stderr and prints exactly the approved text,
    which is not Pekko's. A recording without a stderr file recorded none."""
    base = os.path.join(cases_dir or os.path.join(ROOT, "rust", "app-cases"), case)
    expected = (mark["expected_stdout"] + "\n").encode()
    if expected == read_bytes(base + ".stdout"):
        return False
    expected_stderr = read_bytes(base + ".stderr") if os.path.isfile(base + ".stderr") else b""
    recording, run = run_recording(binary, base)
    return run.returncode == recording["status"]["code"] and run.stdout == expected and run.stderr == expected_stderr


def judge_approved_differences(binary, marks, failing, cases_dir=None):
    """-> (the marked cases that diverge exactly as approved, problems of the other marks)."""
    approved, problems = [], []
    for case, mark in marks.items():
        if case not in failing:
            problems.append(f"approved difference {case}: the replay matches Pekko or has no such case (stale mark)")
        elif is_approved_output(binary, case, mark, cases_dir):
            approved.append(case)
        else:
            problems.append(f"approved difference {case}: the output is not the approved one")
    return approved, problems


def load_recorded_args(base):
    import tomllib
    with open(base + ".toml", "rb") as recording_file:
        return tomllib.load(recording_file)["args"]


def rejects_explicitly(binary, case):
    base = os.path.join(ROOT, "rust", "app-cases", case)
    args = load_recorded_args(base)
    stdin = read_bytes(base + ".stdin")
    r = subprocess.run([binary, *args], input=stdin, capture_output=True, timeout=60)
    return r.returncode == 2 and r.stdout == b"" and REJECTION.encode() in r.stderr


def case_outputs(binary, case):
    """-> (recorded Pekko stdout, stdout of `binary` for the same input) of a recorded case."""
    base = os.path.join(ROOT, "rust", "app-cases", case)
    return read_bytes(base + ".stdout"), run_recording(binary, base)[1].stdout


DEMONSTRATION_RUNS = 2


def diverges_only_in_mutant(mutant_binary, control_binary, case, cases_dir=None, timeout=60):
    """True only when the divergence from Pekko on `case` is demonstrated and caused by the mutation: the unmutated build
    reproduces the recorded Pekko status code and stdout (the two things `rust-anything app replay` compares) and the mutant does not.
    False in every other situation (hang, unreadable recording, missing binary, control that already differs): the caller must then
    run the full replay; this function never concludes that a mutant survived."""
    import tomllib
    base = os.path.join(cases_dir or os.path.join(ROOT, "rust", "app-cases"), case)
    try:
        with open(base + ".toml", "rb") as fh:
            recording = tomllib.load(fh)
        args, expected_code = recording["args"], recording["status"]["code"]
        with open(base + ".stdin", "rb") as fh:
            stdin = fh.read()
        with open(base + ".stdout", "rb") as fh:
            expected_stdout = fh.read()
        outcome = {}
        for label, binary in (("control", control_binary), ("mutant", mutant_binary)):
            outcome[label] = []
            for _attempt in range(DEMONSTRATION_RUNS):   # a timing-dependent case must not decide on one sample
                run = subprocess.run([binary, *args], input=stdin, capture_output=True, timeout=timeout)
                outcome[label].append((run.returncode, run.stdout))
    except (OSError, ValueError, KeyError, subprocess.SubprocessError):
        return False
    recorded = (expected_code, expected_stdout)
    control_always_matches = all(sample == recorded for sample in outcome["control"])
    mutant_always_diverges_the_same_way = all(sample != recorded and sample == outcome["mutant"][0] for sample in outcome["mutant"])
    return control_always_matches and mutant_always_diverges_the_same_way


def first_confirmed_divergence(binary, failing, na, approved_marks, confirm_cause, outputs):
    """CERTIFICATION mode: walks `failing` in replay order and -> (the first case that is not NOT_APPLICABLE, not an approved difference and not
    NA:Q-CFG-30 and whose causality `confirm_cause(case)` demonstrates, how many failing cases were examined); (None, examined) when none does. A case whose
    confirmation fails (including a timeout or an error, which is reported as False) is never a detection: the walk goes on."""
    for examined, case in enumerate(failing, start=1):
        if case in na:
            continue
        if case in approved_marks and is_approved_output(binary, case, approved_marks[case]):
            continue
        if na_q_cfg_30.is_q_cfg_30(*outputs(case)):
            continue
        if confirm_cause(case):
            return case, examined
    return None, len(failing)


def evaluate(binary, result, confirm_cause=None):
    """-> dict(ok, line, applicable_failing, na_problems, passed, total, na_q_cfg_30, other_na). `ok` means every
    applicable case matches Pekko, every NOT_APPLICABLE case is rejected explicitly, and what is left over is only
    NA:Q-CFG-30 (reported apart: not a pass, not a divergence).
    `confirm_cause` (case -> bool) switches on the CERTIFICATION mode of a mutant, opt-in: the evaluation stops at the first failing case whose
    causality it confirms and returns `early_stop=(examined, failing)` with `applicable_failing` holding only that confirmed case (the counts
    of the line are then NOT the full divergence count); when no case is confirmed the evaluation is the exhaustive one. Without it (the diagnostic
    replay.py and the control) the evaluation is always exhaustive."""
    if result.passed is None:
        reason = result.problem or "output not understood"
        tail = (result.stdout.strip() or result.stderr.strip())[-200:]
        return dict(ok=None, line=f"replay output rejected: {reason}; exit {result.returncode}; {tail}", applicable_failing=[], na_problems=[],
                    passed=None, total=None, na_q_cfg_30=[], other_na=0, approved=[])
    passed, total = result.passed, result.total
    na = load_not_applicable()
    failing = result.failures if passed < total else []
    unexplained = [c for c in failing if c not in na]
    outputs_by_case = {}

    def outputs(case):   # one execution of the binary per case, however many times it is asked
        if case not in outputs_by_case:
            outputs_by_case[case] = case_outputs(binary, case)
        return outputs_by_case[case]
    approved_marks = load_approved_differences()
    confirmed_case, examined = (None, 0)
    if confirm_cause is not None:
        confirmed_case, examined = first_confirmed_divergence(binary, failing, na, approved_marks, confirm_cause, outputs)
    na_q_cfg_30_cases = [c for c in unexplained if na_q_cfg_30.is_q_cfg_30(*outputs(c))] if confirmed_case is None else []
    approved, problems = judge_approved_differences(binary, approved_marks, failing)
    applicable_failing = [c for c in unexplained if c not in na_q_cfg_30_cases and c not in approved]
    for case in na:
        if case not in failing:
            problems.append(f"{case}: listed as NOT_APPLICABLE but the replay matches it (stale list)")
        if not rejects_explicitly(binary, case):
            problems.append(f"{case}: the harness did not reject the out-of-domain input explicitly")
    if confirmed_case is not None:
        line = (f"early stop after {examined} of {len(failing)} failing cases: case {confirmed_case} diverges only in the mutant "
                f"(the unmutated build matches Pekko); the other failing cases were not classified")
        return dict(ok=False, line=line, applicable_failing=[confirmed_case], na_problems=problems, passed=None, total=None,
                    na_q_cfg_30=[], other_na=len(na), approved=[], early_stop=(examined, len(failing)))
    applicable_total = total - len(na) - len(na_q_cfg_30_cases) - len(approved)
    applicable_passed = applicable_total - len(applicable_failing)
    apart = f" + {len(approved)} approved difference" if approved else ""
    line = (f"{applicable_passed}/{applicable_total} applicable + {len(na_q_cfg_30_cases)} NA:Q-CFG-30 + "
            f"{len(na)} not applicable{apart} (diverge {len(applicable_failing)})")
    return dict(ok=not applicable_failing and not problems, line=line, applicable_failing=applicable_failing,
                na_problems=problems, passed=applicable_passed, total=applicable_total,
                na_q_cfg_30=na_q_cfg_30_cases, other_na=len(na), approved=approved)
