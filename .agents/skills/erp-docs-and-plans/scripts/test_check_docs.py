"""Run with python3 -B -m unittest discover -s .agents/skills/erp-docs-and-plans/scripts."""
from contextlib import redirect_stderr, redirect_stdout
from io import StringIO
from pathlib import Path
from tempfile import TemporaryDirectory
from unittest import TestCase
from urllib.parse import quote

from check_docs import check


class CheckDocsTests(TestCase):
    def audit(self, plan, fragment="", *, agents="", skill=None):
        with TemporaryDirectory() as folder:
            root = Path(folder)
            (root / "AGENTS.md").write_text(agents, encoding="utf8")
            if skill is not None:
                folder = root / ".agents" / "skills" / "example"
                folder.mkdir(parents=True)
                (folder / "SKILL.md").write_text(skill, encoding="utf8")
            (root / "README.md").touch()
            docs = root / "docs"
            (docs / "plans").mkdir(parents=True)
            (docs / "README.md").write_text(f"[Plan](plans/ERP_ROADMAP.md{fragment})", encoding="utf8")
            (docs / "plans/ERP_ROADMAP.md").write_text(plan, encoding="utf8")
            output = StringIO()
            with redirect_stdout(output), redirect_stderr(output):
                result = check(root)
            return result, output.getvalue()

    def test_skill_requires_a_direct_link_from_agents(self):
        result, output = self.audit("", agents="Use `example`", skill="# Example")
        self.assertEqual(result, 1)
        self.assertIn("Missing from AGENTS.md", output)

    def test_skill_links_must_resolve_in_the_repository(self):
        agents = "[Example](.agents/skills/example/SKILL.md)"
        result, output = self.audit("", agents=agents, skill="[Local](../../../README.md)")
        self.assertEqual(result, 0, output)
        result, output = self.audit("", agents=agents, skill="[Outside](../../../../other/README.md)")
        self.assertEqual(result, 1)
        self.assertIn("SKILL.md:1 -> ../../../../other/README.md", output)

    def test_arabic_heading_and_explicit_anchor(self):
        plan = '## حالة الخطة\n<a id="policies"></a>\n[Go](#policies)'
        result, output = self.audit(plan, "#" + quote("حالة-الخطة"))
        self.assertEqual(result, 0, output)

    def test_missing_sections_report_source_lines(self):
        result, output = self.audit("[broken](#absent)\n~~~\n<a id='absent'></a>\n~~~", "#missing")
        self.assertEqual(result, 1)
        self.assertIn("README.md:1 -> plans/ERP_ROADMAP.md#missing", output)
        self.assertIn("ERP_ROADMAP.md:1 -> #absent", output)

    def test_deferred_section_ends_at_next_peer_heading(self):
        result, output = self.audit("""- [x] Done
<a id="deferred"></a>
## Later
### Part
- [ ] Deferred
- [X] Completed
## Other
- [ ] Open
```
- [ ] Ignored
```
""")
        self.assertEqual(result, 0, output)
        self.assertIn("2/4 checked, 1 open, 1 deferred", output)
