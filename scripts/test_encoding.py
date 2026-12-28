"""Regression tests for strict UTF-8 script I/O under non-UTF-8 system locales."""
import ast
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import textwrap
import unittest

SCRIPTS_DIR = Path(__file__).resolve().parent
REPO_ROOT = SCRIPTS_DIR.parent
MULTILINGUAL_MARKDOWN = (
    "# São Paulo · 東京\n\n"
    "- café and **日本語**\n"
    "  + [X] مرحبا · Привет\n"
    "  * [ ] 👩🏽‍💻 timing 12µs…\n"
)
MULTILINGUAL_DISPLAY = (
    "São Paulo · 東京\n\n"
    "• café and 日本語\n"
    "  ☑ مرحبا · Привет\n"
    "  ☐ 👩🏽‍💻 timing 12µs…\n"
)


def non_utf8_env() -> dict[str, str]:
    """Build an environment that disables Python UTF-8 mode and C-locale coercion."""
    env = dict(os.environ, PYTHONUTF8="0")
    if os.name != "nt":
        env["LC_ALL"] = "C"
        env["LANG"] = "C"
        env["PYTHONCOERCECLOCALE"] = "0"
    return env


def keyword_value(call: ast.Call, name: str):
    for kw in call.keywords:
        if kw.arg == name:
            return kw.value
    return None


def is_const_str(node, expected: str) -> bool:
    return isinstance(node, ast.Constant) and isinstance(node.value, str) and node.value == expected


def is_truthy_const(node) -> bool:
    return isinstance(node, ast.Constant) and bool(node.value)


def is_binary_open(call: ast.Call) -> bool:
    mode = keyword_value(call, "mode")
    if mode is None and isinstance(call.func, ast.Name) and len(call.args) >= 2:
        mode = call.args[1]
    elif mode is None and isinstance(call.func, ast.Attribute) and len(call.args) >= 1:
        mode = call.args[0]
    return isinstance(mode, ast.Constant) and isinstance(mode.value, str) and "b" in mode.value


class ScriptEncodingTests(unittest.TestCase):
    def test_all_scripts_use_explicit_strict_utf8(self):
        violations = []
        for path in sorted(SCRIPTS_DIR.glob("*.py")):
            tree = ast.parse(path.read_text(encoding="utf-8"), filename=str(path))
            for node in ast.walk(tree):
                if not isinstance(node, ast.Call):
                    continue
                errors = keyword_value(node, "errors")
                if errors is not None and not is_const_str(errors, "strict"):
                    violations.append(f"{path.name}:{node.lineno}: non-strict errors={ast.unparse(errors)}")

                encoding = keyword_value(node, "encoding")
                if isinstance(node.func, ast.Attribute) and node.func.attr in ("read_text", "write_text"):
                    if not is_const_str(encoding, "utf-8"):
                        violations.append(f"{path.name}:{node.lineno}: {node.func.attr}() missing encoding='utf-8'")
                elif (
                    (isinstance(node.func, ast.Name) and node.func.id == "open")
                    or (
                        isinstance(node.func, ast.Attribute)
                        and node.func.attr == "open"
                        and not (isinstance(node.func.value, ast.Name) and node.func.value.id == "tarfile")
                    )
                ):
                    if not is_binary_open(node) and not is_const_str(encoding, "utf-8"):
                        violations.append(f"{path.name}:{node.lineno}: text open() missing encoding='utf-8'")
                elif isinstance(node.func, ast.Attribute) and node.func.attr in ("run", "check_output", "Popen"):
                    text_flag = keyword_value(node, "text")
                    uni_flag = keyword_value(node, "universal_newlines")
                    if (is_truthy_const(text_flag) or is_truthy_const(uni_flag)) and not is_const_str(encoding, "utf-8"):
                        violations.append(
                            f"{path.name}:{node.lineno}: subprocess.{node.func.attr}() text mode missing encoding='utf-8'"
                        )
        self.assertEqual(violations, [], "Found implicit or lossy text encoding:\n" + "\n".join(violations))

    def test_cp1252_fails_on_checkbox_json_while_utf8_roundtrips_under_non_utf8_locale(self):
        payload = json.dumps(
            {"elements": [{"key": "editor", "text": MULTILINGUAL_DISPLAY}]},
            ensure_ascii=False,
        ).encode("utf-8")
        # Reproduces Windows CI run 52187539519 where U+2610 (☐ = E2 98 90) breaks CP1252 on 0x90.
        with self.assertRaises(UnicodeDecodeError) as checkbox_err:
            json.dumps({"text": "☐ Camera"}, ensure_ascii=False).encode("utf-8").decode("cp1252")
        self.assertIn("0x90", str(checkbox_err.exception))
        with self.assertRaises(UnicodeDecodeError):
            payload.decode("cp1252")

        probe = textwrap.dedent(
            """
            import json
            import locale
            import os
            from pathlib import Path
            import sys

            folder = Path(sys.argv[1])
            expected_md = json.loads(sys.argv[2])
            expected_display = json.loads(sys.argv[3])
            expected_tokens = json.loads(sys.argv[4])

            if os.name != "nt":
                assert locale.getencoding().lower().replace("-", "") != "utf8", locale.getencoding()

            md_path = folder / "note.md"
            md_path.write_text(expected_md, encoding="utf-8", newline="\\n")
            assert md_path.read_bytes() == expected_md.encode("utf-8")
            assert md_path.read_text(encoding="utf-8") == expected_md

            tree_path = folder / "tree.json"
            tree_path.write_text(
                json.dumps({"elements": [{"key": "editor", "text": expected_display}]}, ensure_ascii=False),
                encoding="utf-8",
            )
            parsed = json.loads(tree_path.read_text(encoding="utf-8"))
            text = parsed["elements"][0]["text"]
            assert text == expected_display
            for token in expected_tokens:
                assert token in text, token

            bad_utf8 = folder / "invalid.json"
            for raw in (b'{"text": "caf\\xe9"}', b'{"text": "\\xe2\\x98"}'):
                bad_utf8.write_bytes(raw)
                try:
                    bad_utf8.read_text(encoding="utf-8")
                except UnicodeDecodeError:
                    pass
                else:
                    raise AssertionError(f"Expected strict UTF-8 rejection for {raw!r}")
            """
        )
        with tempfile.TemporaryDirectory() as folder:
            result = subprocess.run(
                [
                    sys.executable,
                    "-X",
                    "warn_default_encoding",
                    "-W",
                    "error::EncodingWarning",
                    "-c",
                    probe,
                    folder,
                    json.dumps(MULTILINGUAL_MARKDOWN, ensure_ascii=True),
                    json.dumps(MULTILINGUAL_DISPLAY, ensure_ascii=True),
                    json.dumps(
                        ["•", "☑", "☐", "São Paulo", "café", "東京", "日本語", "مرحبا", "Привет", "👩🏽‍💻", "µs"],
                        ensure_ascii=True,
                    ),
                ],
                env=non_utf8_env(),
                capture_output=True,
                encoding="utf-8",
            )
            self.assertEqual(
                result.returncode,
                0,
                f"Non-UTF-8 locale probe failed:\nstdout:\n{result.stdout}\nstderr:\n{result.stderr}",
            )

    def test_external_script_passes_under_non_utf8_locale_without_encoding_warnings(self):
        result = subprocess.run(
            [
                sys.executable,
                "-X",
                "warn_default_encoding",
                "-W",
                "error::EncodingWarning",
                str(SCRIPTS_DIR / "external.py"),
            ],
            cwd=REPO_ROOT,
            env=non_utf8_env(),
            capture_output=True,
            encoding="utf-8",
        )
        self.assertEqual(
            result.returncode,
            0,
            f"scripts/external.py failed under non-UTF-8 locale:\nstdout:\n{result.stdout}\nstderr:\n{result.stderr}",
        )
        for name, token in (
            ("external.json", "☐ Camera"),
            ("external.json", "café"),
            ("external-find.json", "• Ctrl+E switches modes"),
        ):
            tree = json.loads((REPO_ROOT / "target/smoke" / name).read_text(encoding="utf-8"))
            combined = "\n".join(e.get("text") or "" for e in tree["elements"])
            self.assertIn(token, combined)


if __name__ == "__main__":
    unittest.main()
