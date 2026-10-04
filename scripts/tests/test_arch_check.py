"""Tests for scripts/arch-check.py (A1 — no game decision in the interface)."""

from __future__ import annotations

import importlib.util
import json
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().parents[1] / "arch-check.py"
spec = importlib.util.spec_from_file_location("arch_check", SCRIPT)
arch_check = importlib.util.module_from_spec(spec)
spec.loader.exec_module(arch_check)


def count(source: str, drawing: bool = False) -> int:
    return len(arch_check.decision_sites(source, drawing=drawing))


class DecisionSites(unittest.TestCase):
    def test_a_collection_call_that_selects_is_a_site(self):
        for call in ("filter", "sort", "toSorted", "reduce", "find", "findIndex", "findLast", "some", "every"):
            self.assertEqual(count(f"const x = ships.{call}((s) => s.idle);"), 1, call)

    def test_rendering_a_list_is_not_a_site(self):
        self.assertEqual(count("{world.ships.map((ship) => <Row key={ship.id} />)}"), 0)

    def test_an_ordering_comparison_is_a_site(self):
        self.assertEqual(count("if (preview.build_cost > credits) return reason;"), 1)
        self.assertEqual(count("const x = count <= 1 ? a : b;"), 1)

    def test_an_emptiness_test_that_chooses_what_to_draw_is_not_a_site(self):
        self.assertEqual(count("{ship.line_options.length > 0 && <Row />}"), 0)
        self.assertEqual(count("{names.length > 0 ? t(running) : t(none)}"), 0)
        self.assertEqual(count("{line.ship_names.length > 0\n  ? t(running)\n  : t(none)}"), 0)

    def test_an_emptiness_test_anywhere_else_is_a_site(self):
        self.assertEqual(count("const ok = ships.length > 0;"), 1)
        self.assertEqual(count("if (route_ids.length > 0 && ready) go();"), 1)
        self.assertEqual(count("const can = cargo.length > 0 ? sell() : hold();"), 1)
        self.assertEqual(count("const view = { open: rows.length > 0 };"), 1)

    def test_only_an_emptiness_test_is_exempt_in_jsx(self):
        self.assertEqual(count("{ships.length > 3 && <Many />}"), 1)
        self.assertEqual(count("{ships.length >= 1 && <Some />}"), 1)
        self.assertEqual(count("{leg.length > 0.5 && <Long />}"), 1)
        self.assertEqual(count("{ships.length > 0 && cost > credits && <Warn />}"), 1)

    def test_arrows_generics_and_jsx_are_not_comparisons(self):
        source = "\n".join(
            [
                "const layout = new Map<string, Point>();",
                "const run = useCallback(async (): Promise<void> => {}, []);",
                "<button",
                '  type="button"',
                ">",
                "  {label}",
                "</button>",
            ]
        )
        self.assertEqual(count(source), 0)

    def test_arithmetic_and_math_are_sites(self):
        self.assertEqual(count("const p = (ticks / duration) * 100;"), 2)
        self.assertEqual(count("const r = Math.round(value);"), 1)

    def test_an_operator_left_at_the_end_of_a_wrapped_line_is_a_site(self):
        self.assertEqual(count("const total =\n  price *\n  quantity;"), 1)
        self.assertEqual(count("if (\n  cost <\n  credits\n) {}"), 1)

    def test_a_negative_or_quoted_right_operand_is_still_a_comparison(self):
        self.assertEqual(count("const found = index > -1;"), 1)
        self.assertEqual(count('const before = name < "m";'), 1)

    def test_a_star_import_or_export_is_not_arithmetic(self):
        self.assertEqual(count('import * as React from "react";\nexport * from "./x";'), 0)

    def test_jsx_text_between_two_values_is_not_arithmetic(self):
        self.assertEqual(count("{ship.progress} / {ship.duration}"), 0)

    def test_a_literal_index_is_a_site(self):
        self.assertEqual(count("const active = world?.ships[0]?.id ?? null;"), 1)

    def test_equality_on_a_state_is_not_counted(self):
        self.assertEqual(count('const idle = ship.state.kind === "IdleAtBody";'), 0)

    def test_comments_are_ignored(self):
        source = "\n".join(
            [
                "// a > b and list.filter(x)",
                "/* cost * 2",
                "   more / less */",
                "{/* a < b */}",
                'const url = "https://example.test/a";',
            ]
        )
        self.assertEqual(count(source), 0)

    def test_a_site_reports_its_line(self):
        sites = arch_check.decision_sites("const a = 1;\n\nconst b = xs.find(f);")
        self.assertEqual(sites, [(3, "const b = xs.find(f);")])

    def test_a_drawing_file_keeps_its_arithmetic_but_not_its_decisions(self):
        source = "const cx = pos.x * width;\nconst near = Math.abs(dx) > 4;"
        self.assertEqual(count(source), 3)
        self.assertEqual(count(source, drawing=True), 1)


class Ratchet(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)
        for scope in arch_check.SCOPES:
            (self.root / scope).mkdir(parents=True)

    def tearDown(self):
        self.tmp.cleanup()

    def source(self, rel: str, text: str) -> None:
        path = self.root / rel
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8")

    def allow(self, sites: dict[str, int], drawing: list[str] | None = None) -> None:
        data = {"decision_sites": sites, "drawing": drawing or []}
        (self.root / arch_check.ALLOWLIST).write_text(json.dumps(data), encoding="utf-8")

    def recorded(self) -> dict:
        return json.loads((self.root / arch_check.ALLOWLIST).read_text(encoding="utf-8"))

    def test_a_missing_allowlist_fails(self):
        self.assertIn("is missing", arch_check.check(self.root)[0])

    def test_a_file_at_its_recorded_count_passes(self):
        self.source("src/features/a.ts", "const x = xs.find(f);")
        self.allow({"src/features/a.ts": 1})
        self.assertEqual(arch_check.check(self.root), [])

    def test_a_new_site_in_a_recorded_file_fails_and_lists_the_sites(self):
        self.source("src/features/a.ts", "const x = xs.find(f);\nconst y = a > b;")
        self.allow({"src/features/a.ts": 1})
        hits = arch_check.check(self.root)
        self.assertIn("2 decision sites, 1 recorded", hits[0])
        self.assertIn("src/features/a.ts:2: const y = a > b;", hits[2])

    def test_a_site_in_an_unrecorded_file_fails(self):
        self.source("src/ui/new.tsx", "const total = price * quantity;")
        self.allow({})
        self.assertIn("1 decision sites, 0 recorded", arch_check.check(self.root)[0])

    def test_a_file_below_its_count_asks_for_the_allowlist_to_be_lowered(self):
        self.source("src/features/a.ts", "const x = 1;")
        self.allow({"src/features/a.ts": 2})
        self.assertIn("lower the allowlist", arch_check.check(self.root)[0])

    def test_a_removed_file_asks_for_the_allowlist_to_be_lowered(self):
        self.allow({"src/features/gone.ts": 2})
        self.assertIn("lower the allowlist", arch_check.check(self.root)[0])

    def test_test_files_and_files_outside_the_interface_are_not_checked(self):
        self.source("src/features/a.test.ts", "expect(a > b).toBe(true);")
        self.source("src/bindings.ts", "const x = a * b;")
        self.allow({})
        self.assertEqual(arch_check.check(self.root), [])

    def test_a_drawing_file_that_does_not_exist_fails(self):
        self.allow({}, drawing=["src/features/Gone.tsx"])
        self.assertIn("does not exist", arch_check.check(self.root)[0])

    def test_a_drawing_file_may_do_arithmetic(self):
        self.source("src/features/Canvas.tsx", "const cx = pos.x * width;")
        self.allow({}, drawing=["src/features/Canvas.tsx"])
        self.assertEqual(arch_check.check(self.root), [])

    def test_writing_creates_the_allowlist_from_today(self):
        self.source("src/features/a.ts", "const x = xs.find(f);")
        arch_check.write_allowlist(self.root)
        self.assertEqual(self.recorded(), {"decision_sites": {"src/features/a.ts": 1}, "drawing": []})

    def test_writing_lowers_but_never_raises_or_adds(self):
        self.source("src/features/a.ts", "const x = 1;")
        self.source("src/features/b.ts", "const x = a > b;\nconst y = c > d;")
        self.source("src/features/c.ts", "const x = xs.find(f);")
        self.allow({"src/features/a.ts": 3, "src/features/b.ts": 1})
        arch_check.write_allowlist(self.root)
        self.assertEqual(self.recorded()["decision_sites"], {"src/features/b.ts": 1})
        flagged = [hit.split(":")[0] for hit in arch_check.check(self.root) if hit.startswith("A1")]
        self.assertEqual(flagged, ["A1 src/features/b.ts", "A1 src/features/c.ts"])


if __name__ == "__main__":
    unittest.main()
