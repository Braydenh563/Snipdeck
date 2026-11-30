# Spikes

Throwaway Windows experiments (S1 no-activate, S2 IME, S3 long text, S4 Mica). They are
outside the workspace, are never shipped, and have their own `Cargo.lock`.

`cargo deny`, the audit workflow and Dependabot only see the root lockfile, so an advisory
against a dependency of a spike (or of `tools/windows-test/m2-harness`) is **not reported**.
Treat these crates as unaudited: build them only to run the experiment, and do not copy their
dependencies into the app without checking them first.
