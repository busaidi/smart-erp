"""Check local inline links and the ERP documentation index without editing files."""
from pathlib import Path
import re
import sys
from urllib.parse import unquote, urlsplit

APP = Path(__file__).resolve().parents[4]
LINK = re.compile(r"\]\(<?([^\s)>]+)>?(?:\s+\"[^\"]*\")?\)")
TASK = re.compile(r"^\s*[-*+] \[([ xX])\]\s+")


def check(app: Path) -> int:
    docs = app / "docs"
    index = docs / "README.md"
    pages = set(docs.rglob("*.md"))
    skills = set((app / ".agents" / "skills").glob("erp-*/SKILL.md"))
    linked = set()
    errors = []
    count = 0
    for page in sorted(pages | skills | {index, app / "AGENTS.md", app / "README.md"}):
        name = page.relative_to(app)
        if not page.is_file():
            errors.append(f"Missing {name}")
            continue
        done = total = 0
        fence = None
        for number, line in enumerate(page.read_text(encoding="utf-8-sig").splitlines(), 1):
            if fence:
                if line.strip().startswith(fence):
                    fence = None
                continue
            if line.lstrip().startswith(("```", "~~~")):
                fence = line.lstrip()[:3]
                continue
            if task := TASK.match(line):
                total += 1
                done += task[1].lower() == "x"
            for raw in LINK.findall(re.sub(r"`[^`]*`", "", line)):
                url = urlsplit(raw)
                if url.scheme or url.netloc or not url.path:
                    continue
                target = (page.parent / unquote(url.path)).resolve()
                # The framework README also links to upstream resources outside the ERP.
                if page == app / "README.md" and not target.is_relative_to(docs):
                    continue
                if page == index:
                    linked.add(target)
                count += 1
                if not target.is_relative_to(app) or not target.exists():
                    errors.append(f"{name}:{number} -> {raw}")
        if (docs / "plans") in page.parents:
            print(f"{name}: {done}/{total} checked, {total - done} open")
    for page in sorted((pages - {index}) - linked):
        errors.append(f"Missing from docs/README.md: {page.relative_to(app)}")
    print(f"{len(pages)} documentation files, {count} local links, {len(errors)} errors")
    for error in errors:
        print(error, file=sys.stderr)
    return int(bool(errors))


if __name__ == "__main__":
    sys.exit(check(APP))
