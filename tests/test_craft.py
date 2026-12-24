"""Black-box tests against the standalone DocPress executable and its alias."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import sys
import unittest
import zipfile

ROOT = Path(__file__).resolve().parents[1]
EXAMPLE = ROOT / "site/example"
SOURCE = {"source": "chapter.md"}
PLAN = {"plan": "plan.json"}
REVIEW = {"review": "review.json"}


class Craft(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.dir = Path(tmp.name)
        for path in EXAMPLE.glob("*"):
            shutil.copy(path, self.dir)

    def invoke(self, *args, fail=False):
        proc = subprocess.run(args, cwd=self.dir, capture_output=True, text=True, timeout=150)
        if fail:
            self.assertNotEqual(proc.returncode, 0, args)
            return json.loads(proc.stderr)["error"]
        self.assertEqual(proc.returncode, 0, proc.stderr)
        return json.loads(proc.stdout)

    def app(self, command, params=None, *, fail=False, dry=False, envelope=False):
        result = self.invoke("docpress", command, "--params", json.dumps(params or {}),
                             "--json", *(["--dry-run"] if dry else []), fail=fail)
        if fail or dry or envelope:
            return result
        return result.get("result", result) if isinstance(result, dict) and "bytes" in result else result

    def test_standalone_with_empty_path(self):
        executable = shutil.which("docpress")
        env = {**os.environ, "PATH": str(self.dir)}
        result = subprocess.run([executable, "init", "--stdin"], input=json.dumps(SOURCE),
                                env=env, cwd=self.dir, capture_output=True, text=True, check=True)
        self.assertEqual(json.loads(result.stdout)["words"], 14)
        self.assertFalse((self.dir/"docpress.json").exists())
        self.assertEqual(self.invoke("docpress-cli", "info", "--fields", "compressed_words"),
                         {"compressed_words": 14})
        self.app("init", {**SOURCE, "ocr": "false"}, dry=True, fail=True)

    def test_contract(self):
        self.invoke("docpress", "setup")
        manifest = self.dir / "docpress.json"
        self.assertEqual(manifest.read_bytes(), (ROOT/"core-rs/docpress.json").read_bytes())
        catalog = self.invoke("docpress", "schema")
        self.assertEqual(len(catalog),28)
        self.assertEqual(catalog,self.invoke("docpress-cli","schema"))
        self.assertEqual({c["command"] for c in catalog},set(json.loads(manifest.read_text())["commands"]))
        init = self.invoke("docpress", "schema", "init")["input_schema"]["properties"]
        self.assertIs(init["ocr"]["default"],False)
        self.assertEqual(init["max_words"]["default"],0)
        for item in catalog:
            name=item["command"]
            schema=self.invoke("docpress","schema",name)
            params={key: (1 if schema["input_schema"]["properties"][key]["type"]=="integer" else "sample") for key in schema["input_schema"]["required"]}
            plan=self.app(name,params,dry=True)
            self.assertTrue(plan["dry_run"])
            self.assertEqual(plan["backend"],"native")
        self.assertTrue(self.invoke("docpress","init","--source","chapter.md","--max-words","10","--dry-run")["dry_run"])
        self.assertEqual(self.invoke("docpress","init","--source","chapter.md","--max_words","10","--dry-run")["params"]["max_words"],10)
        self.assertEqual(self.app("capabilities")["status"], "ok")
        self.assertTrue(self.app("init", SOURCE, dry=True)["dry_run"])
        self.assertFalse((self.dir/"study.docpress").exists())
        for params in ({"source": "../chapter.md"}, {**SOURCE, "unknown": 1}):
            self.app("init", params, fail=True)
        self.app("export-pdf", {"output": "out.pdf", "mode": "other"}, fail=True)
        self.assertEqual(self.app("init", SOURCE)["words"], 14)
        self.app("init", SOURCE, fail=True)

    def test_edit_review_and_exact_output(self):
        self.app("init", {**SOURCE, "target": 40})
        self.assertEqual(self.app("next")["blocks"][0]["id"], "b00001")
        self.app("delete", {"block":"b00001","match":"42","reason":"test"}, fail=True)
        self.assertEqual(self.app("info")["edit_count"], 0)
        self.assertEqual(self.app("apply", PLAN)["compressed_words"], 9)
        self.app("export-md", {"output":"out.md"}, fail=True)
        self.assertFalse((self.dir/"out.md").exists())
        self.app("review-template", {"output":"blank.json"})
        self.app("review-submit", {"review":"blank.json"}, fail=True)
        self.app("review-submit", REVIEW)
        self.app("export-md", {"output":"out.md"})
        self.assertEqual((self.dir/"out.md").read_text(), "The catalog contains 42 maps from the nineteenth century.\n")
        audit = json.loads((self.dir/"out.md.audit.json").read_text())
        self.assertEqual(audit["review"]["constraint_status"], "unmet")
        self.assertEqual(audit["report"]["semantic_status"], "reviewed")
        self.app("export-md", {"output":"chapter.md"}, fail=True)
        self.app("export-md", {"output":"out.md"}, fail=True)
        self.assertEqual((self.dir/"chapter.md").read_bytes(), (EXAMPLE/"chapter.md").read_bytes())
        self.app("reset", {"block":"b00001"})
        self.app("review-submit", REVIEW, fail=True)
        self.assertTrue(self.app("undo")["reviewed"])
        self.assertFalse(self.app("redo")["reviewed"])
        self.app("audit", {"output":"audit.json"})
        self.assertEqual(self.app("history")["undo"], 3)
        (self.dir/"study.docpress/canonical.md").write_text("changed")
        self.app("info", fail=True)

    def test_glossary_keep_chunk_and_highlight(self):
        self.app("init", SOURCE)
        bid = {"block":"b00001"}
        self.app("glossary-add", {"term":"maps","definition":"Cartographic documents"})
        self.assertTrue(self.app("glossary", {"query":"carto"}))
        self.assertEqual(self.app("page", {"page":1})["relevant_glossary"][0]["term"],"maps")
        self.app("glossary-remove", {"term":"maps"})
        self.assertTrue(self.app("pages"))
        self.app("inspect", {"output":"inventory.json"})
        self.assertTrue(self.app("block",bid)["blocks"][0]["hard_protected_spans"])
        self.app("keep",bid)
        self.assertEqual(self.app("next")["remaining_uncompressed_blocks"],0)
        self.app("undo")
        (self.dir/"keep.json").write_text(json.dumps([{"block_id":"b00001",
            "keep_texts":["The catalog","contains 42 maps from the nineteenth century."],
            "bridges":[" "],"reason":"Remove the aside"}]))
        self.assertEqual(self.app("highlight", {"highlights":"keep.json"})["compressed_words"],9)
        self.assertTrue(self.app("diff")["blocks"][0]["changed"])

    def test_anchors_and_side_by_side(self):
        self.app("init",SOURCE)
        self.app("delete",{"block":"b00001","match":", as we have already mentioned,","reason":"Remove the aside"})
        self.app("review-submit",REVIEW)
        self.app("export-html",{"output":"out.html","mode":"side-by-side"})
        self.assertIn("dp-sbs-table",(self.dir/"out.html").read_text())

    @unittest.skipUnless(shutil.which("libreoffice"),"needs LibreOffice")
    def test_docx(self):
        self.app("init",SOURCE)
        result=self.app("export-docx",{"output":"out.docx"},envelope=True)
        if sys.platform != "win32":
            self.assertEqual(result["bytes"], (self.dir/result["path"]).stat().st_size)
        with zipfile.ZipFile(self.dir/"out.docx") as z:
            self.assertIn("word/document.xml",z.namelist())
        self.assertEqual(self.app("init",{"source":"out.docx","project":"second.docpress"})["format"],"docx")

    @unittest.skipUnless(shutil.which("pdftotext") and any(shutil.which(p) for p in
                         ("google-chrome","chromium","libreoffice")),"needs PDF tools")
    def test_pdf_preview_and_reimport(self):
        self.app("init",SOURCE)
        self.app("apply",PLAN)
        self.app("export-pdf",{"output":"final.pdf"},fail=True)
        self.assertTrue(self.app("draft-pdf",{"output":"draft.pdf"})["draft"])
        self.app("review-submit",REVIEW)
        result=self.app("export-pdf",{"output":"final.pdf"},envelope=True)
        if sys.platform != "win32":
            self.assertEqual(result["bytes"], (self.dir/result["path"]).stat().st_size)
        text=subprocess.check_output(["pdftotext",self.dir/"final.pdf","-"],text=True)
        self.assertIn("42 maps"," ".join(text.split()))
        self.assertNotIn("mentioned",text)
        self.assertTrue((self.dir/"final.pdf").read_bytes().startswith(b"%PDF-"))
        self.assertEqual(self.app("init",{"source":"final.pdf","project":"again.docpress"})["format"],"pdf")

    def test_cli_craft_04_budget_and_errors(self):
        for fmt, budget in (("json", 80), ("ndjson", 512)):
            proc = subprocess.run(
                ["docpress", "schema", "--fields", "command", "--format", fmt, "--max-bytes", str(budget)],
                cwd=self.dir, capture_output=True, timeout=15, check=True,
            )
            self.assertGreater(len(proc.stdout), 0)
            self.assertLessEqual(len(proc.stdout), budget)
            for line in proc.stdout.decode("utf-8").splitlines():
                json.loads(line)
        too_small = subprocess.run(
            ["docpress", "schema", "--max-bytes", "10"],
            cwd=self.dir, capture_output=True, text=True, timeout=15,
        )
        self.assertEqual(too_small.returncode, 3)
        err = json.loads(too_small.stderr)["error"]
        self.assertEqual(err["code"], "OUTPUT_BUDGET_TOO_SMALL")
        self.assertEqual(err["category"], "validation")
        self.assertTrue(err["type"].startswith("urn:docpress:error:"))
        unknown_flag = subprocess.run(
            ["docpress", "--unknown-flag-probe=1"],
            cwd=self.dir, capture_output=True, text=True, timeout=15,
        )
        self.assertEqual(unknown_flag.returncode, 2)
        self.assertEqual(json.loads(unknown_flag.stderr)["error"]["code"], "UNKNOWN_OPTION")
        missing_cmd = subprocess.run(
            ["docpress", "schema", "nonexistent-probe-999"],
            cwd=self.dir, capture_output=True, text=True, timeout=15,
        )
        self.assertEqual(missing_cmd.returncode, 6)
        self.assertEqual(json.loads(missing_cmd.stderr)["error"]["code"], "COMMAND_NOT_FOUND")
        out_file = self.dir / "schema-out.json"
        saved = self.invoke("docpress", "schema", "--result-file", str(out_file))
        self.assertTrue(saved["saved"])
        self.assertEqual(len(json.loads(out_file.read_text(encoding="utf-8"))), 28)
        self.assertEqual(
            [c["command"] for c in self.invoke("docpress", "schema", "--search", "export", "--limit", "2")],
            ["export-pdf", "export-docx"],
        )

    def test_version_and_preflight(self):
        for name in ("docpress", "docpress-cli"):
            version = self.invoke(name, "version")
            self.assertEqual(version["version"], "6.3.0")
            self.assertEqual(version["generator_version"], "0.6.0")
        init_schema = self.invoke("docpress", "schema", "init")
        self.assertTrue(init_schema["input_examples"])
        self.assertTrue(
            self.invoke(
                "docpress", "capabilities", "--dry-run", "--verbose", "--quiet", "--format", "ndjson", "--json"
            )["dry_run"]
        )
        for flag, value, code in (
            ("--max-bytes", "10", "OUTPUT_BUDGET_TOO_SMALL"),
            ("--max-bytes", "63", "OUTPUT_BUDGET_TOO_SMALL"),
            ("--fields", " , ", "INVALID_FIELD_MASK"),
            ("--items-path", "missing-slash", "INVALID_INPUT"),
        ):
            with self.subTest(flag=flag, value=value):
                err = self.invoke("docpress", "init", "--source", "chapter.md", flag, value, fail=True)
                self.assertEqual(err["code"], code)
                self.assertFalse((self.dir / "study.docpress").exists())
        receipt = self.invoke("docpress", "init", "--source", "chapter.md", "--max-bytes", "64")
        self.assertEqual(receipt, {"backend_succeeded": True, "retryable": False, "truncated": True})
        self.assertTrue(self.invoke("docpress", "info", "--max-bytes", "19")["truncated"])

    def test_missing_and_broken_inputs_name_the_file(self):
        def run(*args):
            proc = subprocess.run(["docpress", *args], cwd=self.dir, capture_output=True,
                                  text=True, timeout=15)
            return proc.returncode, json.loads(proc.stderr)["error"]

        cases = [
            (("info",), 6, "PROJECT_NOT_FOUND", "study.docpress"),
            (("init", "--source", "nowhere.md"), 6, "INPUT_NOT_FOUND", "nowhere.md"),
            (("init", "--source", "chapter.md", "--project", "no/study"), 6, "NOT_FOUND", "no:"),
        ]
        for args, exit_code, code, named in cases:
            with self.subTest(args=args):
                status, error = run(*args)
                self.assertEqual((status, error["code"]), (exit_code, code))
                self.assertIn(named, error["message"])
        self.app("init", SOURCE)
        status, error = run("apply", "--plan", "nowhere.json")
        self.assertEqual((status, error["code"]), (6, "INPUT_NOT_FOUND"))
        for command, flag in (("apply", "--plan"), ("highlight", "--highlights"),
                              ("review-submit", "--review")):
            with self.subTest(command=command):
                status, error = run(command, flag, "chapter.md")
                self.assertEqual((status, error["code"]), (3, "INVALID_INPUT"))
                self.assertIn("chapter.md", error["message"])
        status, error = run("inspect", "--output", "no/inventory.json")
        self.assertEqual((status, error["code"]), (6, "NOT_FOUND"))
        self.assertIn("no:", error["message"])
        self.assertEqual(self.app("info")["edit_count"], 0)

    def test_previews_fail_like_the_real_call(self):
        self.app("init", SOURCE)
        (self.dir / "taken.json").write_text("mine")
        (self.dir / "short.md.audit.json").write_text("mine")
        for command, output in (("audit", "taken.json"), ("export-md", "short.md")):
            for dry in (True, False):
                with self.subTest(command=command, dry=dry):
                    error = self.app(command, {"output": output}, dry=dry, fail=True)
                    self.assertEqual(error["code"], "OUTPUT_PATH_EXISTS")
        self.assertEqual((self.dir / "taken.json").read_text(), "mine")
        self.assertFalse((self.dir / "short.md").exists())

    def test_pagination_never_runs_a_write_nor_hides_data(self):
        error = self.invoke("docpress", "init", "--source", "chapter.md", "--limit", "1", fail=True)
        self.assertEqual(error["code"], "INVALID_INPUT")
        self.assertFalse((self.dir / "study.docpress").exists())
        self.app("init", SOURCE)
        self.invoke("docpress", "next", "--page-size", "1", fail=True)
        page = self.invoke("docpress", "next", "--items-path", "/blocks", "--page-size", "1")
        self.assertEqual(len(page["blocks"]), 1)
        self.invoke("docpress", "glossary", "--search", "maps", fail=True)

    def test_short_forms(self):
        preview = self.invoke("docpress", "init", "--source", "chapter.md", "--ocr", "--dry-run")
        self.assertIs(preview["params"]["ocr"], True)
        (self.dir / "params.json").write_text(json.dumps(SOURCE))
        self.assertEqual(self.invoke("docpress", "init", "--params", "@params.json")["words"], 14)
        self.assertEqual(self.invoke("docpress", "glossary", "add", "--term", "maps",
                                     "--definition", "Charts")["glossary_count"], 1)

    @unittest.skipIf(sys.platform == "win32", "Windows uses access lists")
    def test_document_copies_are_private(self):
        def mode(name):
            return (self.dir / name).stat().st_mode & 0o777

        self.app("init", SOURCE)
        self.assertEqual(mode("study.docpress"), 0o700)
        for name in ("canonical.md", "state.json", "style_manifest.json"):
            self.assertEqual(mode(f"study.docpress/{name}"), 0o600, name)
        self.app("export-md", {"output": "out.md"})
        for name in ("out.md", "out.md.audit.json"):
            self.assertEqual(mode(name), 0o600, name)

    def test_output_failure_after_write(self):
        proc = subprocess.run(
            ["docpress", "init", "--source", "chapter.md", "--fields", "missing",
             "--result-file", "incomplete.json"],
            cwd=self.dir, capture_output=True, timeout=15,
        )
        self.assertEqual(proc.returncode, 1)
        error = json.loads(proc.stderr)["error"]
        self.assertEqual(error["code"], "OUTPUT_AFTER_SUCCESS")
        self.assertIs(error["retryable"], False)
        self.assertEqual(error["next_actions"], [])
        self.assertIs(error["details"]["backend_succeeded"], True)
        self.assertIs(error["details"]["retryable"], False)
        self.assertEqual(error["details"]["cause"], "INVALID_INPUT")
        self.assertEqual(error["details"]["project"], "study.docpress")
        self.assertFalse((self.dir / "incomplete.json").exists())
        self.assertEqual(self.app("info")["compressed_words"], 14)
        self.assertEqual(self.invoke("docpress", "info", "--fields", "missing",
                                     fail=True)["code"], "INVALID_INPUT")

    def test_write_receipt_without_result_file(self):
        error = self.invoke("docpress", "init", "--source", "chapter.md",
                            "--fields", "missing", fail=True)
        self.assertEqual(error["code"], "OUTPUT_AFTER_SUCCESS")
        self.assertEqual(self.app("info")["compressed_words"], 14)
        error = self.invoke("docpress", "inspect", "--output", "inventory.json",
                            "--items-path", "/missing", fail=True)
        self.assertEqual(error["code"], "OUTPUT_AFTER_SUCCESS")
        self.assertEqual(error["details"]["output"], "inventory.json")
        self.assertEqual(json.loads((self.dir / "inventory.json").read_bytes())["words"], 14)

    def test_result_file_cleanup(self):
        path = self.dir / "existing.json"
        path.write_bytes(b"previous result")
        init = ("docpress", "init", "--source", "chapter.md", "--result-file", str(path))
        self.invoke(*init, "--dry-run", "--fields", "missing", fail=True)
        self.assertEqual(path.read_bytes(), b"previous result")
        self.assertEqual(self.invoke(*init, fail=True)["code"], "OUTPUT_PATH_EXISTS")
        self.assertEqual(path.read_bytes(), b"previous result")
        self.assertFalse((self.dir / "study.docpress").exists())
        saved = self.dir / "full-result-with-a-long-file-name.json"
        summary = self.invoke("docpress", "init", "--source", "chapter.md",
                              "--result-file", str(saved), "--max-bytes", "64")
        self.assertEqual(summary, {"saved": True, "bytes": saved.stat().st_size})
        self.assertEqual(json.loads(saved.read_bytes())["words"], 14)

    @unittest.skipUnless(Path("/dev/full").exists(), "needs a failing stdout device")
    def test_saved_result_survives_broken_stdout(self):
        with open("/dev/full", "wb") as sink:
            proc = subprocess.run(
                ["docpress", "init", "--source", "chapter.md", "--result-file", "saved.json"],
                cwd=self.dir, stdout=sink, stderr=subprocess.PIPE, timeout=15,
            )
        self.assertEqual(proc.returncode, 1)
        self.assertEqual(json.loads(proc.stderr)["error"]["code"], "OUTPUT_AFTER_SUCCESS")
        self.assertEqual(json.loads((self.dir / "saved.json").read_bytes())["words"], 14)
