# A case of the check-all self-test fails under a slow run

**Observed:** on 2026-12-21 a pre-push run of `scripts/check-all.sh` failed once in the
Normalize tree self-test, which runs `scripts/test-check-all.sh` after a cycle of the real tree.
The case that failed is "a runner stopped by TERM stops its checks rather than waiting for them to
end". That run took 155 s, against about 95 s otherwise. The next run passed unchanged.

**Where:** `scripts/test-check-all.sh`, the case of a runner stopped by TERM, as
`scripts/test-normalize-tree.sh` runs it. The case looks timing dependent, which makes it a defect
of the suite, not noise (AGENTS.md section 5).

Drafted: 2026-12-22
