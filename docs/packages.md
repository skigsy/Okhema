# Reviewing native packages

Building and testing 1.8 packages also needs CMake for the TLS dependency and Python 3 for the client checks. Each build tests the extracted executable with separate synthetic readers, a transfer and revocation. The installer tests repeat the reader switch. For a local check run `python3 scripts/test-clients.py /path/to/okhema`. These build tools are unnecessary for users of a packaged binary.

Each build starts as a review copy. Running the manual workflow uploads short-lived artifacts to the repository's Actions run, which can be public. It does not create a tag or a GitHub release.

From a clean native checkout with PowerShell 7.2 or later, a C toolchain, Rust and its rust-docs component, run `./scripts/package.ps1 -Output ../new-output`. Use a new directory. The host triple in each filename identifies the OS and architecture. Windows uses ZIP. Linux and macOS use tar.gz to retain executable permissions.

Each archive includes a SOURCE.txt link to the exact Git revision, license, dependency and standard library notices, release notes, update guide and build.json. Check the full Git commit and executable digest against independently reviewed build output. Check the archive SHA-256 against a trusted copy of the digest before extraction. An adjacent checksum only detects accidental corruption if someone can replace both files. The packaging script adds no publisher signature.

On a clean account with PowerShell and no Rust, use the reviewed checkout's test-package.ps1 with the full archive path, trusted SHA-256 and source commit. The test uses a new temporary directory and retains the two disposable workspace states for inspection. It verifies preview, setup, a local brief, transfer after a reverted edit and restoration of a closed checkpoint. Both writers are scripted CLI processes. A separate fresh-agent trial is needed to evaluate discovery.

For a manual check, extract the archive, run the included okhema executable with `release`, then `init Studio --preview` for a new directory. Review the plan before applying. Keep older workspaces with their original binaries. Follow UPDATE.md before touching any real workspace. Never rewind an active ledger to reproduce the test.

## Memory artwork

Run `python scripts/test-artwork.py` with the Chromium headless shell and Playwright version in [CI](../.github/workflows/ci.yml). This compares the rendered map label with Memory and checks the decoded pixels around both chart headings. For an intentional redesign, inspect the new artwork at both widths before updating the crop coordinates or digests. Changing the SVG title alone leaves the visible label untouched.

## Native workspace checks

Run [Native workspace checks](../.github/workflows/platforms.yml) on a reviewed revision. It uses the pinned installers, creates temporary workspaces and tests [platform behavior](platforms.md) on five hosted runners. It also tests the optional encoder from source against the pinned model. Only the hosted jobs register and remove native timers. No tag or release is created.

For a local smoke test with Python 3.12 or later, run `python -X utf8 scripts/test-platforms.py --upgrade`. Use a trusted checkout and a temporary directory outside any workspace. This downloads the pinned release and its 1.6.0 predecessor. Omit `--upgrade` to skip the older download. Add `--browser` with the Playwright version and browser engines in the workflow to test the generated graph.

## One-command installer checks

Each installer pins the version, archive SHA-256 and executable SHA-256 for its supported hosts. Use the output of the same clean packaging run for every host. Compare archive hashes with the build logs and executable hashes with both build.json and the release receipt. Keep the tag on the commit inside build.json. The installer pins and README can follow in separate commits.

To check a local archive, use PowerShell 7 on its native host.

```powershell
./scripts/test-install.ps1 -Archive <path-to-archive>
```

The test uses a new temporary directory. It checks rejection of a damaged archive, install into a path with spaces, a repeat without a download, refusal to replace an existing file, the installed runtime digest and the offline illustration demo. No existing projects or user PATH values are changed.

Before publishing, run **Review native packages** on the candidate branch. Check the workflow revision and all five package results. On that exact commit, run **Verify one-command install** with the package run ID. It checks the completed run and host artifact, then stages the candidate hashes in a temporary installer. Compare the hashes independently with the package logs. The public installer remains unchanged.

To rehearse a trusted native build locally before updating the installer, use the same checkout that produced the archive.

```powershell
./scripts/test-install.ps1 -Archive <file> -StageCommit <full-build-commit> -StageSha256 <verified-archive-sha256>
```

Okhema 1.8.0 ships on Windows x64, Linux x64 and ARM64, and macOS on Apple silicon and Intel. Both workflows require all five native packages from one run. Verify the Apple silicon archive, installer and upgrade recovery on `macos-26`. A shell running under Rosetta should select the ARM64 build. Keep the [download guide](../INSTALL.md#packaged-downloads) on the last verified release until every platform passes.

After updating pins on a later commit, test the same package run ID again. Point both raw installer links in the download guide at the verified installer commit in a separate documentation commit. This time the workflow requires the checked-in installer to accept the archive. After publication, leave the input empty to test the public commands on fresh runners. Check each platform and the files people can download before announcing a release.
