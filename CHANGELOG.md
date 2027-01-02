# Changelog

## 0.1.2 (2027-01-01)

Docs-only release; no code change from 0.1.1. The README, which is also the
crate's front page on docs.rs and crates.io, now explains the math behind the crate from
the intuition to the exact statements, with figures, references, runnable examples and the
numbers those examples print.

## 0.1.1 (2026-12-29)

Metadata-only republish so this crate has a home and a source link.

- Added `repository` pointing at https://github.com/SuperInstance/strip-check; 0.1.0 was published with no repository metadata.
- Sibling path dependencies replaced by registry dependencies now that each crate has its own repository. No source changes.
- Python package metadata gained `[project.urls]`; the Python version stays 0.1.0.

## 0.1.0 (unreleased)

First release. See README.md and SPEC.md.

Fixed before release (2026-12-29): the strip test compared only the ticks
both runs reached, so a stripped run that stopped early passed, and a run
whose only shared checkpoint was the tick-0 start passed with nothing
compared. Now checkpoints in one log only refuse the run, and a run with no
shared checkpoint after tick 0 is COULD-NOT-LOOK, never a pass.
`StripReport` gains `compared_after_start`; `compared_after_start()` is new.
