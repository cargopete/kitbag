# AGENTS.md

Notes for coding agents working in this repository.

## Lessons

Notes from finished jobs, one line each, oldest first. Agents add one line at the end of a job and never repeat an existing line. At most 15 lines: when full, merge or replace the oldest. Format: `- YYYY-MM-DD: what went wrong, what was corrected, or what was faster.`

- 2026-12-13: Adding adapters also needs a NO_HOOKS entry in hook_files.rs and updates to the hardcoded target-id lists in tests/cli.rs and src/profile_io.rs tests; lib tests catch both.
