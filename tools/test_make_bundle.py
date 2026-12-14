"""Tests for tools/make_bundle.py's guard on the folder it replaces (HM-227).

    python tools/test_make_bundle.py

The bundle folder is always called HLA-MP, like a default clone of the repo,
so --out set to the folder holding the clone used to delete the clone.
"""
import os, sys, tempfile, unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import make_bundle  # noqa: E402


def touch(path):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    open(path, "w").close()


class FolderProblem(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.base = self.tmp.name
        # A pretend clone called HLA-MP, as a default clone is.
        self.repo = os.path.join(self.base, "HLA-MP")
        os.makedirs(os.path.join(self.repo, ".git"))
        touch(os.path.join(self.repo, "Cargo.toml"))

    def tearDown(self):
        self.tmp.cleanup()

    def problem(self, out):
        return make_bundle.folder_problem(os.path.join(out, "HLA-MP"), root=self.repo)

    def test_out_holding_the_repo_is_refused(self):
        self.assertIn("is the repo", self.problem(self.base))
        self.assertTrue(os.path.isdir(os.path.join(self.repo, ".git")))

    def test_folder_holding_the_repo_is_refused(self):
        # --out names a folder whose HLA-MP sits above the repo.
        outer = os.path.join(self.base, "x")
        repo = os.path.join(outer, "HLA-MP", "nested")
        os.makedirs(repo)
        p = make_bundle.folder_problem(os.path.join(outer, "HLA-MP"), root=repo)
        self.assertIn("holds it", p)

    def test_relative_out_naming_the_parent_is_refused(self):
        old = os.getcwd()
        os.chdir(self.repo)
        try:
            self.assertIsNotNone(self.problem(os.path.abspath("..")))
        finally:
            os.chdir(old)

    def test_this_repo_is_refused(self):
        self.assertIn("is the repo", make_bundle.folder_problem(make_bundle.ROOT))

    def test_missing_folder_is_fine(self):
        self.assertIsNone(self.problem(os.path.join(self.repo, "target", "bundle")))

    def test_empty_folder_is_fine(self):
        out = os.path.join(self.repo, "target", "bundle")
        os.makedirs(os.path.join(out, "HLA-MP"))
        self.assertIsNone(self.problem(out))

    def test_old_bundle_is_replaced(self):
        out = os.path.join(self.repo, "target", "bundle")
        f = os.path.join(out, "HLA-MP")
        for name in ("hlamp.exe", "steam_api64.dll", "README.txt", "LICENSE.txt",
                     os.path.join("addon", "hlamp", "addoninfo.txt")):
            touch(os.path.join(f, name))
        self.assertIsNone(self.problem(out))

    def test_other_folder_called_hla_mp_is_kept(self):
        out = os.path.join(self.base, "elsewhere")
        f = os.path.join(out, "HLA-MP")
        touch(os.path.join(f, "hlamp.exe"))
        touch(os.path.join(f, "addon", "hlamp", "addoninfo.txt"))
        os.makedirs(os.path.join(f, ".git"))  # another clone, say
        self.assertIn("does not look like a bundle", self.problem(out))

    def test_bundle_missing_the_program_is_kept(self):
        out = os.path.join(self.base, "elsewhere")
        touch(os.path.join(out, "HLA-MP", "README.txt"))
        self.assertIn("does not look like a bundle", self.problem(out))

    def test_file_called_hla_mp_is_refused(self):
        out = os.path.join(self.base, "elsewhere")
        touch(os.path.join(out, "HLA-MP"))
        self.assertIn("not a bundle folder", self.problem(out))


if __name__ == "__main__":
    unittest.main()
