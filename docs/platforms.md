# Platform plan and acceptance for 0.2.4

Start from 9099795 (Linux [main run](https://github.com/ViniTamanhao/runic/actions/runs/49871566652) passed). Keep Linux x86_64 as the reference desktop. Target Apple Silicon macOS next. Require real editor, filesystem, recovery and desktop workflows on each before declaring parity. Check Windows libraries independently. Treat Linux ARM64 and Intel Mac as additional test targets until exercised.

## Audit and sequence

1. **Correctness**. Save compares a displaced inode but reopens names after checking parents. Explorer checks then mutates by path and can report failure after a successful rename. Bind operations to directories, refuse unsupported metadata, retain racing versions and test post-install errors. Keep Linux state paths, JSON byte paths, checkpoint locks and portable workspace TOML.
2. **Maintenance**. Validate one Rune revision and both dependency graphs separately before platform code. Require existing byte, revision, selection, history, presentation and two-host tests. Compare release workloads with the same fixtures.
3. **Compatibility**. Isolate openat2, rename flags, xattrs, inotify and directory conventions in the shell. Test native event reconciliation, primary modifiers and dialogs. Preserve explicit reload. Keep the parser pure and editor independent.
4. **Testing and distribution**. Replace single Ubuntu CI, isolate replay homes, and separate Wayland, portal and /proc probes from portable checks. Require extracted archives, checksums and native evidence before shipping.
5. **Performance**. Compare repeated optimized Runtime, session, recovery, bare layout and warm search samples. Optimize demonstrated work without weakening fresh discovery or source mapping. Record gaps separately from measurements.
