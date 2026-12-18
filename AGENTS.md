# NEURO-X agent instructions

## Canonical acceptance
- Follow `docs/ACCEPTANCE_LV.md` (master Cursor task) until a verified GitHub Releases USB FINAL is published and re-downloaded.
- Track progress in `docs/STATUS.tsv`. Update after every fix/test cycle.
- Do not ask the user for new tasks covering requirements already in ACCEPTANCE_LV.md.
- Do not stop after the first green test. Do not weaken requirements to pass tests.
- Physical disks: never write. Use temporary QEMU RAW disks only.
- On session limits: commit, write `docs/RESUME.md` with SHA and next command, continue from there.

## Build / verify
```bash
./tools/verify_all.sh
```
Release packaging only after `verify_all.sh` PASS for the same IMG SHA.

## Known regressions (must stay green)
- `python3 tools/test_usb_return.py <IMG> out/usb-return-XXX` — Live must not write when NX already installed; clean reinstall must clear old facts.
- `python3 tools/probe_release.py <IMG>` — live/cancel/gpt gates.
- `cargo test -p nx -- --nocapture` including experience + recovery.
