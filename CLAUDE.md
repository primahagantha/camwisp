# CLAUDE.md — Stub Pointer

Panduan agen kanonis ada di **[AGENTS.md](AGENTS.md)**.
Canonical agent guidance lives in AGENTS.md — this file is only a pointer.

**Private test evidence stays local.** Never send or commit test outputs to GitHub or other external services, including images, camera or audio samples, screenshots, reports, logs, traces, timings, identifiers, model outputs and even anonymized aggregates. This covers commit messages, patches, PRs, issues, comments, CI inputs and artifacts, websites, release notes and installers. Keep evidence in ignored local storage under `.codex/result/` or `target/`. Only publish source, synthetic fixtures, procedures and intended acceptance criteria. Review every staged path and diff, all outgoing commits and package contents before a push. Never force-add ignored files or bypass privacy checks. Release approval does not authorize sharing test evidence.

For other project guidance, edit AGENTS.md instead (architecture
invariants, build/test commands, coding conventions, commit/version rules,
release gatekeeper). Unique former CLAUDE.md content (concurrency rules,
Android/JNI guidelines, HUD/VU UI notes, commit type/scope descriptions and
examples) was consolidated into AGENTS.md §4–§5.
