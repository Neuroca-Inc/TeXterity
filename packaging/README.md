# Packaging TeXterity

The release binary is `texterity`. Curriculum, command data, SQLite migrations,
the RaTeX font set, and the native renderer are compiled into the application;
there is no browser runtime, JavaScript engine, network service, system TeX
installation, CDN, or first-run download in its runtime dependency closure.

Build packages only after the release gates pass. The scripts run those gates,
perform a locked release build, execute the staged binary's display-free
`--self-check` against a fresh temporary data directory, enforce the 60 MiB
artifact target, normalize staged POSIX permissions, and write
`target/package/SHA256SUMS`.

Package names and installer versions are derived from the Cargo workspace
version. Both package scripts first use `cargo xtask release-version` to obtain
that value. The command verifies that the
Linux AppStream release, macOS bundle versions, Windows assembly identity,
Debian control template, and WiX product-version binding all match that Cargo
version. `TEXTERITY_VERSION` is never a version source or fallback; release
automation may set it only as an equality assertion, and any value that differs
from Cargo metadata is rejected before verification or compilation begins.

| Host | Command | Outputs |
|---|---|---|
| Linux | `./scripts/package-release.sh` | portable `.tar.gz` and installable `.deb` |
| macOS | `./scripts/package-release.sh` | unsigned `.app` inside a `.zip` |
| Windows | `./scripts/package-release.ps1` | portable `.zip` and WiX `.msi` installer |

The Linux archive is the specification's portable AppImage-equivalent artifact:
extract it beneath a chosen prefix and run `bin/texterity`. The Debian package
installs the binary, desktop entry, AppStream metadata, notices, and scalable
icon under conventional `/usr` paths.

The Windows script requires the pinned WiX command-line tool used in CI:

```powershell
dotnet tool install --global wix --version 5.0.2
```

It also uses the Windows SDK's `mt.exe` to embed the checked-in DPI-awareness
and least-privilege application manifest before staging the executable.

Set `TEXTERITY_CODESIGN_IDENTITY` on macOS to sign the bundle. Windows signing,
macOS notarization, and platform store submission deliberately remain
credentialed release-operator steps; the source tree contains no signing key.
Follow [the release checklist](RELEASE_CHECKLIST.md) before publishing any
artifact.
