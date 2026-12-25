# Reviewing native packages

Okhema is distributed as a source preview. These scripts prepare review copies. Running the manual workflow uploads short-lived artifacts to the repository's Actions run, which can be public. It does not create a tag or a GitHub release.

From a clean native checkout with PowerShell 7.2 or later, a C toolchain, Rust and its rust-docs component, run `./scripts/package.ps1 -Output ../new-output`. Use a new directory. The host triple in each filename identifies the OS and architecture. Windows uses ZIP. Linux and macOS use tar.gz to retain executable permissions.

Each archive includes the matching Git source, license, dependency and standard library notices, release notes, update guide and build.json. Check the full Git commit and executable digest against independently reviewed build output. Check the archive SHA-256 against a trusted copy of the digest before extraction. An adjacent checksum only detects accidental corruption if someone can replace both files. The packaging script adds no publisher signature.

On a clean account with PowerShell and no Rust, use the reviewed checkout's test-package.ps1 with the full archive path, trusted SHA-256 and source commit. The test uses a new temporary directory and retains the two disposable workspace states for inspection. It verifies preview, setup, a local brief, transfer after a reverted edit and restoration of a closed checkpoint. Both writers are scripted CLI processes. A separate fresh-agent trial is needed to evaluate discovery.

For a manual check, extract the archive, run the included okhema executable with `release`, then `init Studio --preview` for a new directory. Review the plan before applying. Keep older workspaces with their original binaries. Follow UPDATE.md before touching any real workspace. Never rewind an active ledger to reproduce the test.
