#!/usr/bin/env python3
"""Lint docs/project/ against the ten mechanical rules in
references/lint-rules.md of the project-docs-workflow skill.

Stdlib only. Reads only docs/project/. Exits 1 if any violation is
printed, 0 otherwise. Never writes anything.
"""

import os
import re
import subprocess
import sys

REPO_ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
DOCS_ROOT = os.path.join(REPO_ROOT, "docs", "project")

HANDOVER_HEADINGS = [
    "## State at a glance",
    "## Done",
    "## Not done, and why",
    "## Findings",
    "## Decisions taken",
    "## Changes to todo.md and ledger.md",
    "## Next steps",
    "## Corrections",
]

ACCEPTED_SAME_MINUTE_HANDOVERS = {
    "2026-12-02-1712-a.md",
    "2026-12-02-1712-b.md",
}

VIOLATIONS = []


def report(path, line, message):
    rel = os.path.relpath(path, DOCS_ROOT)
    VIOLATIONS.append("docs/project/%s:%s: %s" % (rel, line, message))


def rel_path(path):
    return os.path.relpath(path, DOCS_ROOT).replace(os.sep, "/")


def list_md_files():
    out = []
    for dirpath, dirnames, filenames in os.walk(DOCS_ROOT):
        for name in sorted(filenames):
            if name.endswith(".md"):
                out.append(os.path.join(dirpath, name))
    return sorted(out)


def read_lines(path):
    with open(path, "r", encoding="utf-8") as fh:
        return fh.read().splitlines()


def is_legacy_exempt(rel):
    """Legacy-exempt from rule 7, rule 10 and handover heading checks."""
    if rel.startswith("archive/"):
        return True
    if rel.startswith("research/R-"):
        return True
    if rel.startswith("reference/"):
        return True
    if rel.startswith("review-notes/") or "/review-notes/" in rel:
        return True
    base = os.path.basename(rel)
    if base == "decisions-register.md":
        return True
    if base.startswith("hub-"):
        return True
    if rel == "plans/P-001-hub/implementation.md":
        return True
    if rel.startswith("handovers/"):
        m = re.match(r"^(\d{4}-\d{2}-\d{2})", base)
        if m and m.group(1) < "2026-12-03":
            return True
    return False


# ---------------------------------------------------------------------------
# Rule 10: no em/en dashes; paragraphs not hard wrapped.
# ---------------------------------------------------------------------------

DASH_RE = re.compile(r"[\u2013\u2014]")


def is_code_fence(line):
    return line.strip().startswith("```")


def is_prose_line(line):
    s = line.strip()
    if not s:
        return False
    if s.startswith("#"):
        return False
    if s.startswith("|"):
        return False
    if re.match(r"^[-*+]\s", s) or re.match(r"^\d+[.)]\s", s):
        return False
    if s.startswith(">"):
        return False
    if re.match(r"^-{3,}$", s):
        return False
    return True


def check_rule10(path, rel, lines):
    if is_legacy_exempt(rel):
        return
    in_fence = False
    for i, line in enumerate(lines):
        if is_code_fence(line):
            in_fence = not in_fence
            continue
        if in_fence:
            continue
        for m in DASH_RE.finditer(line):
            report(path, i + 1, "rule 10: em/en dash character in %r" % line.strip()[:80])
            break
    # hard-wrap check: adjacent prose lines, first under 60 chars,
    # second starting with a lowercase letter.
    in_fence = False
    for i in range(len(lines) - 1):
        if is_code_fence(lines[i]):
            in_fence = not in_fence
            continue
        if in_fence:
            continue
        cur, nxt = lines[i], lines[i + 1]
        if not is_prose_line(cur) or not is_prose_line(nxt):
            continue
        if len(cur.rstrip()) >= 60:
            continue
        first_char = nxt.lstrip()[:1]
        if first_char.isalpha() and first_char.islower():
            report(
                path,
                i + 1,
                "rule 10: hard-wrapped paragraph (line under 60 chars "
                "followed by a lowercase continuation line)",
            )


# ---------------------------------------------------------------------------
# Rule 1: todo.md shape.
# ---------------------------------------------------------------------------

SHA_RE = re.compile(r"\b[0-9a-f]{40}\b")


def check_rule1(todo_path, lines):
    for i, line in enumerate(lines):
        if "[x]" in line:
            report(todo_path, i + 1, "rule 1: todo.md has a [x] (done) line")
        if SHA_RE.search(line):
            report(todo_path, i + 1, "rule 1: todo.md has a 40 character hex sha")
        if re.search(r"\bSUPERSEDED\b", line) or re.search(r"\bSTALE\b", line):
            report(todo_path, i + 1, "rule 1: todo.md uses SUPERSEDED or STALE")
    if len(lines) > 150:
        report(todo_path, len(lines), "rule 1: todo.md has more than 150 lines")


# ---------------------------------------------------------------------------
# Rule 3: Now section at most 5 items.
# ---------------------------------------------------------------------------

def section_lines(lines, heading_prefix):
    """Yield (line_no, line) for bullet lines under a '## heading' section."""
    in_section = False
    for i, line in enumerate(lines):
        if line.startswith("## "):
            in_section = line.strip().lower().startswith(heading_prefix.lower())
            continue
        if in_section and re.match(r"^\s*-\s", line):
            yield i, line


def check_rule3(todo_path, lines):
    items = list(section_lines(lines, "## Now"))
    if len(items) > 5:
        report(todo_path, items[0][0] + 1, "rule 3: Now section has more than 5 items (%d)" % len(items))


# ---------------------------------------------------------------------------
# Rule 4: every Parked line has a Revive when: clause.
# ---------------------------------------------------------------------------

def check_rule4(todo_path, lines):
    for i, line in section_lines(lines, "## Parked"):
        if "Revive when:" not in line:
            report(todo_path, i + 1, "rule 4: Parked line has no Revive when: clause")


# ---------------------------------------------------------------------------
# Rule 2 and rule 9: task ID resolution, uniqueness, one owner plan.
# ---------------------------------------------------------------------------

TASK_ID_RE = re.compile(r"\bP-(\d{3})-T(\d+)\b")
INCIDENT_ID_RE = re.compile(r"\bI-(\d{3})\b")
QUESTION_ID_RE = re.compile(r"\bQ-(\d{3})\b")
PLAN_ID_RE = re.compile(r"\bP-(\d{3})\b")
DECISION_ID_RE = re.compile(r"\bD-(\d{3})\b")
RESEARCH_ID_RE = re.compile(r"^R-(\d{3})-")


def find_plan_dirs():
    plans_root = os.path.join(DOCS_ROOT, "plans")
    if not os.path.isdir(plans_root):
        return {}
    out = {}
    for name in sorted(os.listdir(plans_root)):
        full = os.path.join(plans_root, name)
        if not os.path.isdir(full):
            continue
        m = re.match(r"^P-(\d{3})-", name)
        if m:
            out[m.group(1)] = full
    return out


def check_rule2_and_9(todo_path, todo_lines):
    plan_dirs = find_plan_dirs()

    # Collect every P-NNN-Tn definition across implementation.md and
    # remaining-tasks.md, to detect duplicate ownership (rule 2) and to
    # resolve todo.md references.
    definitions = {}  # task id -> list of plan dir names it is defined in
    for num, plan_dir in plan_dirs.items():
        for fname in ("implementation.md", "remaining-tasks.md"):
            fpath = os.path.join(plan_dir, fname)
            if not os.path.isfile(fpath):
                continue
            text = "\n".join(read_lines(fpath))
            for m in TASK_ID_RE.finditer(text):
                tid = "P-%s-T%s" % (m.group(1), m.group(2))
                definitions.setdefault(tid, set()).add(os.path.basename(plan_dir))

    for tid, owners in definitions.items():
        if len(owners) > 1:
            report(
                todo_path,
                1,
                "rule 2: task ID %s is defined in more than one plan (%s)"
                % (tid, ", ".join(sorted(owners))),
            )

    # Collect incident IDs on disk.
    incidents_dir = os.path.join(DOCS_ROOT, "incidents")
    incident_ids = set()
    if os.path.isdir(incidents_dir):
        for name in os.listdir(incidents_dir):
            m = re.match(r"^I-(\d{3})-", name)
            if m:
                incident_ids.add(m.group(1))

    # Resolve every ID referenced in todo.md item lines.
    for i, line in enumerate(todo_lines):
        if not re.match(r"^\s*-\s", line):
            continue
        for m in TASK_ID_RE.finditer(line):
            tid = "P-%s-T%s" % (m.group(1), m.group(2))
            if tid not in definitions:
                report(
                    todo_path,
                    i + 1,
                    "rule 2: task ID %s does not resolve to any plan's "
                    "implementation.md or remaining-tasks.md" % tid,
                )
        for m in INCIDENT_ID_RE.finditer(line):
            iid = m.group(1)
            if iid not in incident_ids:
                report(
                    todo_path,
                    i + 1,
                    "rule 2: incident ID I-%s does not resolve to a file "
                    "under incidents/" % iid,
                )
        for m in QUESTION_ID_RE.finditer(line):
            pass  # presence in todo.md's own Waiting on owner section is checked below

    # Q-NNN items must themselves be defined (open) in todo.md's Waiting on owner
    # section; a Q-NNN referenced anywhere else in todo.md must appear there too.
    waiting_ids = set()
    in_waiting = False
    for line in todo_lines:
        if line.startswith("## "):
            in_waiting = line.strip().lower().startswith("## waiting on owner")
            continue
        if in_waiting:
            m = re.match(r"^\s*-\s*Q-(\d{3})\b", line)
            if m:
                waiting_ids.add(m.group(1))
    for i, line in enumerate(todo_lines):
        if not re.match(r"^\s*-\s", line):
            continue
        for m in QUESTION_ID_RE.finditer(line):
            qid = m.group(1)
            if qid not in waiting_ids:
                report(
                    todo_path,
                    i + 1,
                    "rule 2: question ID Q-%s is not open in todo.md's "
                    "Waiting on owner section" % qid,
                )

    # Rule 9: sequential, unique numbering per kind.
    def check_sequence(path_for_report, kind, numbers):
        if not numbers:
            return
        nums = sorted(int(n) for n in numbers)
        seen = set()
        for n in nums:
            if n in seen:
                report(path_for_report, 1, "rule 9: %s-%03d is duplicated" % (kind, n))
            seen.add(n)
        expected = list(range(1, max(seen) + 1))
        missing = [n for n in expected if n not in seen]
        if missing:
            report(
                path_for_report,
                1,
                "rule 9: %s IDs are not sequential, missing %s"
                % (kind, ", ".join("%s-%03d" % (kind, n) for n in missing)),
            )

    check_sequence(todo_path, "P", plan_dirs.keys())

    research_dir = os.path.join(DOCS_ROOT, "research")
    research_nums = set()
    if os.path.isdir(research_dir):
        for name in os.listdir(research_dir):
            m = RESEARCH_ID_RE.match(name)
            if m:
                research_nums.add(m.group(1))
    check_sequence(os.path.join(research_dir, "."), "R", research_nums)

    decisions_path = os.path.join(DOCS_ROOT, "decisions.md")
    if os.path.isfile(decisions_path):
        decision_nums = set()
        for line in read_lines(decisions_path):
            m = re.match(r"^## D-(\d{3})\b", line)
            if m:
                decision_nums.add(m.group(1))
        check_sequence(decisions_path, "D", decision_nums)

    if incident_ids:
        check_sequence(incidents_dir, "I", incident_ids)


# ---------------------------------------------------------------------------
# Rule 5 and rule 6: handovers.
# ---------------------------------------------------------------------------

HANDOVER_NAME_RE = re.compile(r"^(\d{4}-\d{2}-\d{2}-\d{4})(-[a-z])?\.md$")


def git_head_blob(rel_from_repo_root):
    try:
        out = subprocess.run(
            ["git", "-C", REPO_ROOT, "show", "HEAD:%s" % rel_from_repo_root],
            capture_output=True,
            text=True,
            check=False,
        )
    except OSError:
        return None
    if out.returncode != 0:
        return None
    return out.stdout


def check_handovers():
    handovers_dir = os.path.join(DOCS_ROOT, "handovers")
    if not os.path.isdir(handovers_dir):
        return
    index_path = os.path.join(handovers_dir, "INDEX.md")
    index_text = ""
    if os.path.isfile(index_path):
        index_text = "\n".join(read_lines(index_path))

    for name in sorted(os.listdir(handovers_dir)):
        if name == "INDEX.md" or not name.endswith(".md"):
            continue
        fpath = os.path.join(handovers_dir, name)
        rel = rel_path(fpath)

        # Rule 5: filename pattern.
        if name not in ACCEPTED_SAME_MINUTE_HANDOVERS and not HANDOVER_NAME_RE.match(name):
            report(fpath, 1, "rule 5: handover filename does not match YYYY-MM-DD-HHMM.md")

        lines = read_lines(fpath)

        # Rule 5: every heading from the template (skip legacy handovers).
        if not is_legacy_exempt(rel):
            text = "\n".join(lines)
            for heading in HANDOVER_HEADINGS:
                if heading not in text:
                    report(fpath, 1, "rule 5: handover is missing heading %r" % heading)

        # Rule 5: a line in INDEX.md.
        if "(%s)" % name not in index_text and name not in index_text:
            report(fpath, 1, "rule 5: handover has no line in INDEX.md")

        # Rule 6: handover files are immutable once committed.
        git_rel = "docs/project/handovers/%s" % name
        head_blob = git_head_blob(git_rel)
        if head_blob is None:
            continue  # not committed under this path yet, skip
        current = "\n".join(lines)
        if head_blob.rstrip("\n") != current.rstrip("\n"):
            report(fpath, 1, "rule 6: handover was modified after the commit that created it")


# ---------------------------------------------------------------------------
# Rule 7: plan Monitoring section, and done-plan Acceptance ticks.
# ---------------------------------------------------------------------------

def check_rule7(path, rel, lines):
    if is_legacy_exempt(rel):
        return
    text = "\n".join(lines)
    if "## Monitoring" not in text:
        report(path, 1, "rule 7: plan has no Monitoring section")

    status_line = None
    for line in lines:
        m = re.match(r"^Status:\s*(.+)$", line.strip())
        if m:
            status_line = m.group(1).lower()
            break
    if status_line and "done" in status_line.split(","):
        in_acceptance = False
        for i, line in enumerate(lines):
            if line.startswith("## "):
                in_acceptance = line.strip().lower().startswith("## acceptance")
                continue
            if in_acceptance and re.match(r"^\s*-\s*\[", line):
                if not re.match(r"^\s*-\s*\[x\]", line):
                    report(path, i + 1, "rule 7: plan is done but an Acceptance line is not ticked")


# ---------------------------------------------------------------------------
# Rule 8: ledger.md proven live rows.
# ---------------------------------------------------------------------------

DATE_RE = re.compile(r"^\d{4}-\d{2}-\d{2}$")


def check_rule8(ledger_path, lines):
    header_idx = None
    header_cols = None
    for i, line in enumerate(lines):
        if line.strip().startswith("|") and "State" in line and "Feature" in line:
            header_idx = i
            header_cols = [c.strip() for c in line.strip().strip("|").split("|")]
            break
    if header_idx is None or header_cols is None:
        return
    try:
        state_col = header_cols.index("State")
        proven_col = header_cols.index("Last proven")
        evidence_col = header_cols.index("Evidence")
    except ValueError:
        return

    for i in range(header_idx + 2, len(lines)):
        line = lines[i]
        if not line.strip().startswith("|"):
            continue
        cols = [c.strip() for c in line.strip().strip("|").split("|")]
        if len(cols) <= max(state_col, proven_col, evidence_col):
            continue
        if cols[state_col] != "proven live":
            continue
        proven = cols[proven_col]
        evidence = cols[evidence_col]
        date_match = re.search(r"\d{4}-\d{2}-\d{2}", proven)
        if not date_match or proven.lower().startswith("none") or proven.lower() == "n/a":
            report(ledger_path, i + 1, "rule 8: proven live row has no dated evidence")
        if not evidence or evidence.lower() in ("none", "n/a", "-"):
            report(ledger_path, i + 1, "rule 8: proven live row has no evidence link")


# ---------------------------------------------------------------------------
# Main
# ---------------------------------------------------------------------------

def main():
    if not os.path.isdir(DOCS_ROOT):
        print("docs/project/ not found at %s" % DOCS_ROOT, file=sys.stderr)
        return 1

    all_files = list_md_files()

    for path in all_files:
        rel = rel_path(path)
        lines = read_lines(path)
        check_rule10(path, rel, lines)
        if os.path.basename(path) == "plan.md" and rel.startswith("plans/"):
            check_rule7(path, rel, lines)

    todo_path = os.path.join(DOCS_ROOT, "todo.md")
    if os.path.isfile(todo_path):
        todo_lines = read_lines(todo_path)
        check_rule1(todo_path, todo_lines)
        check_rule3(todo_path, todo_lines)
        check_rule4(todo_path, todo_lines)
        check_rule2_and_9(todo_path, todo_lines)

    check_handovers()

    ledger_path = os.path.join(DOCS_ROOT, "ledger.md")
    if os.path.isfile(ledger_path):
        check_rule8(ledger_path, read_lines(ledger_path))

    if VIOLATIONS:
        for v in VIOLATIONS:
            print(v)
        print("%d violation(s)" % len(VIOLATIONS))
        return 1

    print("docs/project/ clean: no violations")
    return 0


if __name__ == "__main__":
    sys.exit(main())
