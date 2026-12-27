# ASTER Billing

ASTER is a Windows desktop billing and inventory application for medical wholesale. It is being built in Rust with eframe/egui and SQLite.

## Development status

The workspace includes billing, stock, returns, customer and supplier accounts, day and cash books, and reports. Startup opens a compact financial-year/date chooser, then either first-run administrator setup or login. After successful login the workspace maximizes. The first-run password is stored as an Argon2 hash; ASTER does not create a default account or password.

## Using ASTER

Open **⋮ → Help** beside the notification bell or press **F1** in the workspace. The guide opens at the current task. Use **Ctrl+F** to search, select a screenshot to enlarge it, and press **Esc** to return. The [illustrated user guide](aster/docs/help.md) also works outside the application.

The application embeds the Markdown guide and its PNGs at build time. Each section uses a level-two heading and each article uses a level-three heading, a screenshot link, an introductory line, numbered steps and a final note. Register new image keys in the document viewer. Keep each step on one line.

To refresh the screenshots, run `cargo test --locked help_capture -- --ignored` from `aster`. The capture test renders sample records in a temporary database and replaces the PNGs in `docs/screens`. Inspect the images before rebuilding. The optional Help preview in `target/help.png` shows the screenshots embedded when the test binary was compiled.

## Build and run

Install the Rust stable toolchain and the Windows build tools required by eframe, then run from the `aster` directory:

```powershell
cargo run
```

Check formatting with:

```powershell
cargo fmt --check
```

The project uses the bundled SQLite library through `rusqlite`. `cargo fmt --check` and `cargo check` pass after the current UI refactor. The app has not been relaunched since these UI changes; Cargo still prints a non-fatal path canonicalization warning in this environment.

## Application data

The SQLite database is created at `%LOCALAPPDATA%\Aster\aster.sqlite3`. Financial-year metadata and user credentials are stored there; business records remain empty. Startup logs are appended under `%LOCALAPPDATA%\Aster\logs\aster.log`.

## About ASTER

The About window reads the version and developer credit from Cargo package metadata. After changing dependencies or embedded fonts, run `python tools/notices.py` from `aster/` on Windows with a populated Cargo cache and Python fontTools installed. Normal builds embed the resulting `docs/third-party.zip` directly. Review entries with only licence identifiers for missing notices before distribution.

## Legacy references

Files in `resource/` are reference material only. The old Access databases are not imported, copied, or migrated; ASTER will start with a new SQLite database and empty business data.

## Windows update channel

Keep source, Git history, shop files and credentials in private storage. The only update channel is [Aster-Releases](https://github.com/TheSunGodNikaa/Aster-Releases). Nothing is published by running ASTER or its tests.

When an update is ready, use a stable tag like `v0.2.0` matching the Cargo version and attach exactly one `ASTER-0.2.0-x64.msi` with matching version numbers. Write public release notes without customer information. Confirm that GitHub reports a SHA-256 digest on the uploaded asset before publishing. The digest checks integrity against the release metadata. It does not independently authenticate a publisher if the GitHub account is compromised.

Automatic checks use Windows curl over HTTPS. The app saves verified downloads under `%LOCALAPPDATA%\Aster\updates`. Windows PowerShell and .NET recheck the hash before starting Windows Installer. Test a real upgrade with sample data before rollout.


### Practice with a separate shop

From the `aster` directory, run `cargo run --locked -- --test-shop`. Verify the **[TEST SHOP]** window title before creating a year, administrator and practice records. The separate shop persists in `%LOCALAPPDATA%\Aster-Test`. Start without this flag for normal use. **Create account** on the sign-in screen grants full access to the current shop after administrator approval.
