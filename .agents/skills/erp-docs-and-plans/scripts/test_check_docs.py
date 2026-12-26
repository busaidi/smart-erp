"""Run with python3 -B -m unittest discover -s .agents/skills/erp-docs-and-plans/scripts."""
from contextlib import redirect_stderr, redirect_stdout
from io import StringIO
from pathlib import Path
from tempfile import TemporaryDirectory
from unittest import TestCase
from urllib.parse import quote

from check_docs import check


class CheckDocsTests(TestCase):
    def audit(self, plan, fragment=""):
        with TemporaryDirectory() as folder:
            root = Path(folder)
            (root / "AGENTS.md").touch()
            (root / "README.md").touch()
            docs = root / "docs"
            (docs / "plans").mkdir(parents=True)
            (docs / "README.md").write_text(f"[Plan](plans/ERP_ROADMAP.md{fragment})", encoding="utf8")
            (docs / "plans/ERP_ROADMAP.md").write_text(plan, encoding="utf8")
            output = StringIO()
            with redirect_stdout(output), redirect_stderr(output):
                result = check(root)
            return result, output.getvalue()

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
