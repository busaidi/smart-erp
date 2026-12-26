"""Check local inline links and the ERP documentation and skill indexes."""
from functools import cache
from pathlib import Path
import re
import sys
from urllib.parse import unquote, urlsplit

APP = Path(__file__).resolve().parents[4]
LINK = re.compile(r"\]\(<?([^\s)>]+)>?(?:\s+\"[^\"]*\")?\)")
TASK = re.compile(r"^\s*[-*+] \[([ xX])\]\s+")
ANCHOR = re.compile(r"""<a\s+(?:id|name)=["']([^"']+)["']""", re.I)
HEADING = re.compile(r"^(#{1,6})\s+(.+)")


def markdown_lines(page: Path):
    fence = None
    for number, line in enumerate(page.read_text(encoding="utf-8-sig").splitlines(), 1):
        if fence:
            if line.strip().startswith(fence):
                fence = None
            continue
        if line.lstrip().startswith(("```", "~~~")):
            fence = line.lstrip()[:3]
            continue
        yield number, line


def anchors(page: Path) -> set[str]:
    ids = set()
    for _, line in markdown_lines(page):
        ids.update(ANCHOR.findall(re.sub(r"`[^`]*`", "", line)))
        if heading := HEADING.match(line):
            title = re.sub(r"\[([^\]]+)\]\([^)]+\)", r"\1", heading[2])
            slug = re.sub(r"[^\w -]", "", title.strip().lower()).replace(" ", "-")
            candidate = slug
            suffix = 0
            while candidate in ids:
                suffix += 1
                candidate = f"{slug}-{suffix}"
            ids.add(candidate)
    return ids


def check(app: Path) -> int:
    app = app.resolve()
    section_ids = cache(anchors)
    docs = app / "docs"
    index = docs / "README.md"
    pages = set(docs.rglob("*.md"))
    agents = app / "AGENTS.md"
    skills = set((app / ".agents" / "skills").glob("*/SKILL.md"))
    listed_skills = set()
    linked = set()
    errors = []
    count = 0
    for page in sorted(pages | skills | {index, agents, app / "README.md"}):
        name = page.relative_to(app)
        if not page.is_file():
            errors.append(f"Missing {name}")
            continue
        done = total = deferred = 0
        in_deferred = pending_deferred = False
        for number, line in markdown_lines(page):
            prose = re.sub(r"`[^`]*`", "", line)
            if page == docs / "plans" / "ERP_ROADMAP.md":
                if "deferred" in ANCHOR.findall(prose):
                    pending_deferred = True
                if (heading := HEADING.match(line)) and len(heading[1]) <= 2:
                    in_deferred = pending_deferred
                    pending_deferred = False
            if task := TASK.match(line):
                total += 1
                if task[1].lower() == "x":
                    done += 1
                elif in_deferred:
                    deferred += 1
            for raw in LINK.findall(prose):
                url = urlsplit(raw)
                if url.scheme or url.netloc or not (url.path or url.fragment):
                    continue
                target = (page.parent / unquote(url.path)).resolve() if url.path else page
                # The framework README also links to upstream resources outside the ERP.
                if page == app / "README.md" and not target.is_relative_to(docs):
                    continue
                if page == index and url.path:
                    linked.add(target)
                if page == agents and target in skills:
                    listed_skills.add(target)
                count += 1
                if not target.is_relative_to(app) or not target.exists():
                    errors.append(f"{name}:{number} -> {raw}")
                elif url.fragment and target.is_file() and target.suffix == ".md":
                    if unquote(url.fragment) not in section_ids(target):
                        errors.append(f"{name}:{number} -> {raw} (missing section)")
        if (docs / "plans") in page.parents:
            print(f"{name}: {done}/{total} checked, {total - done - deferred} open, {deferred} deferred")
    for page in sorted((pages - {index}) - linked):
        errors.append(f"Missing from docs/README.md: {page.relative_to(app)}")
    for skill in sorted(skills - listed_skills):
        errors.append(f"Missing from AGENTS.md: {skill.relative_to(app)}")
    print(f"{len(pages)} documentation files, {len(skills)} skills, {count} local links, {len(errors)} errors")
    for error in errors:
        print(error, file=sys.stderr)
    return int(bool(errors))


if __name__ == "__main__":
    sys.exit(check(APP))
