"""Validate native MSI table wiring without installing or packaging ASTER."""
import tempfile
import unittest
from pathlib import Path
import package_windows as setup


class InstallerOptions(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        m = setup.m
        self.db = m.init_database(str(Path(folder.name) / "tables.msi"), setup.schema,
                                  "Setup test", m.gen_uuid(), "Test", "1.0.0")
        self.addCleanup(self.db.Close)
        setup.add_install_options(self.db)
        setup.add_setup_ui(self.db)
        self.db.Commit()

    def rows(self, table, fields):
        columns = ", ".join("`" + col + "`" for col in fields.split())
        view = self.db.OpenView(f"SELECT {columns} FROM `{table}`")
        view.Execute(None)
        result = []
        while (record := view.Fetch()):
            result.append(tuple(record.GetString(i + 1) for i in range(len(fields.split()))))
        view.Close()
        return result

    def test_dialog_links(self):
        dialogs = dict(self.rows("Dialog", "Dialog Control_First"))
        controls = self.rows("Control", "Dialog_ Control Control_Next")
        names = {(d, c) for d, c, _ in controls}
        for d, first in dialogs.items():
            self.assertIn((d, first), names)
        for d, _, following in controls:
            if following:
                self.assertIn((d, following), names)
        events = self.rows("ControlEvent", "Dialog_ Control_ Event Argument")
        for d, c, event, arg in events:
            self.assertIn((d, c), names)
            if event in ("NewDialog", "SpawnDialog"):
                self.assertIn(arg, dialogs)
        for step in [("Welcome", "Next", "NewDialog", "Options"),
                     ("Options", "Next", "NewDialog", "Confirm"),
                     ("Confirm", "Back", "NewDialog", "Options"),
                     ("ChooseFolder", "Cancel", "[INSTALLDIR]", "[PREBROWSE]"),
                     ("Options", "Defaults", "[DESKTOPSHORTCUT]", "{}"),
                     ("Options", "Defaults", "[STARTSHORTCUT]", "1")]:
            self.assertIn(step, events)

    def test_upgrade_settings(self):
        saved = dict(self.rows("Registry", "Name Value"))
        self.assertEqual(saved["InstallFolder"], "[INSTALLDIR]")
        self.assertEqual(saved["Start"], "v[STARTSHORTCUT]")
        self.assertEqual(saved["Desktop"], "v[DESKTOPSHORTCUT]")
        for sequence in ("InstallExecuteSequence", "InstallUISequence"):
            actions = dict(self.rows(sequence, "Action Condition"))
            for action in ("RecallFolder", "RecallStart", "RecallDesktop"):
                self.assertIn("NOT OPTIONSSET", actions[action])
            self.assertIn("NOT PREVSTART", actions["RecallStart"])
            self.assertIn('PREVDESKTOP = "v1"', actions["RecallDesktop"])
        shortcuts = dict(self.rows("Shortcut", "Directory_ Target"))
        self.assertEqual(shortcuts, {"DesktopFolder": "[#AsterExe]",
                                     "ProgramMenuFolder": "[#AsterExe]"})


if __name__ == "__main__":
    unittest.main()
