# do-harness platform binary

Prebuilt `do-harness` executable for a single `os`/`cpu` pair. It is an
implementation detail of the `do-harness` launcher package, which pins it in
`optionalDependencies`: npm filters those by platform and fetches only the
binary that matches the machine, so no compiler, network fetch or install
script runs on your side.

Install the launcher instead of this package:

    npm install -g do-harness
    npx do-harness --help

The launcher resolves this package at run time and re-executes the binary with
your arguments and environment, so the CLI behaves exactly like the native
build.

- Source, documentation and issues: <https://github.com/d-o-hub/do-harness>
- Release notes: <https://github.com/d-o-hub/do-harness/releases>
- The binary is the same artifact as the versioned GitHub Release asset, and
  every publish carries npm provenance from the release workflow.
- Licence: MIT. The full text ships next to this file as `LICENSE`.
