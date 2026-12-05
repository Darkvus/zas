# winget

`manifests/d/Darkvus/Zas/<version>/` is laid out as `microsoft/winget-pkgs` expects
and passes `winget validate --manifest <folder>`.

To publish a version: copy that folder to the same path in a fork of
`microsoft/winget-pkgs`, check `InstallerSha256` against the release's
`SHA256SUMS.txt`, and open the pull request by hand (or use `wingetcreate update`).
The pull request is the one thing this repository does not do for you.
