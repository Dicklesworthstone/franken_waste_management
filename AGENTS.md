# AGENTS.md - FrankenWaste

> Rules for AI coding agents implementing FrankenWaste (crates `fwaste-*`, binary `fwaste`). The workspace rules in
> `~/AGENTS.md` also apply; where this file is stricter, this file wins. The user's instructions override both.

The plan is `COMPREHENSIVE_PLAN_FOR_FRANKEN_WASTE_MANAGEMENT.md` (v1.2). It is assembled from `planning/plan_parts/`,
so never hand-edit it. The work is the bead graph in `.beads/` (prefix `fw`), and each bead quotes the plan text it
needs. Read the bead before the plan. Look up a section with `grep -n '^## 45' COMPREHENSIVE_PLAN_FOR_FRANKEN_WASTE_MANAGEMENT.md`.

## Rule 0: working capability over process

- **The product is code that runs and refuses correctly.** Beads, registries, logs and evidence bundles serve it.
  A process artifact exists only if it names its consumer, the gate it enforces, the defect it prevents and when it
  retires.
- **Real code and real tests come in the same unit of work.** Never:
  - fake a test;
  - present mocks or fixtures as live proof;
  - weaken an assertion;
  - regenerate a golden file to force a pass;
  - hard-code a success path;
  - commit `todo!()` or `unimplemented!()` on a production path.

  The only stubs are at the out-of-process boundary (the labelled `fa` stub, GATE-FA-02).
- **A typed refusal beats a fabricated number.** Every refusal has an `FWASTE-REF-nnn` code and a next action.
  Refusal-only work never closes a bead that promises a capability.
- **Report honestly.** Name the exact command and its result. If a check did not run, say so. Never call
  self-review independent verification.

## Safety

- **Never delete a file without the user's written permission.** That includes files you created. Never run
  `git reset --hard`, `git clean`, `git stash` or `rm -rf`, or anything else that discards work, yours or another
  agent's.
- **Work on `main`, in this checkout.** No branches and no pull requests. After a push, mirror `main` to `master`
  (`git push origin main main:master`).
- **Never use a worktree, for any reason.** That means no `git worktree add`, no agent or harness worktree isolation,
  and no second clone or staging copy of this repository under another name. By January 2027 about 250 staging
  clones held 104 finished changes that had never reached `main`. To test a fixed snapshot while the tree keeps
  changing, give rch a commit: `rch exec --base COMMIT --clean-overlay --no-overlay -- cargo ...`.
- **Signal only processes you started.**
  - Keep the child handle or the recorded PID (`$!`), or the process group you created.
  - Bound every run with a timeout (`timeout -k 10 <secs> ...`).
  - Never signal by name or pattern: no `pkill`, no `killall`, no kills fed by `pgrep`.
  - Fault injection that kills an `fa` Worker kills that Worker's PID only (ADR-VER-04).
- **Keep simulators silent.** Never let an Apple Simulator produce audio. Run
  `~/.local/bin/ensure-simulator-audio-safe prepare` before any Simulator work.
- **Protect data and money.**
  - Operator data and anything in `.env` stay out of git and out of rch syncs: rch ignores `.gitignore`, so list
    such paths in `.rchignore` too.
  - FrankenWaste never links FrankenSim (`fs-*`) or franken_accounting (`fa`, `fa-*`). It calls `fa` only as a
    pinned out-of-process Worker (ADR-SUB-05; `xtask check-allowlist` enforces this).

## Build, lint and test

Cargo is shimmed to [rch](https://github.com/Dicklesworthstone/remote_compilation_helper): builds and tests run on
remote Linux workers. Never bypass the shim. Pass `-j 1` so a saturated fleet can still admit the job. If rch refuses
for capacity (`RCH-E330`), retry later. Do not change `.rch/` policy to force a local build.

Host tools are the exception. rch cannot intercept a cargo alias, so `cargo xtask …` builds xtask on this machine.
`cargo run` builds on a Linux worker, then refuses to bring the Linux binary back to a macOS host (`RCH-E327`).
Where local builds are not allowed, run xtask's checks through its tests: `cargo test --workspace` includes
`gate_scope_01`, which runs `check-allowlist` on this repository.

Before every commit that touches Rust, run these from the repository root. `xtask check-agents-md` runs this block
on a clean checkout under `target/check-agents-md/`, so keep every line working. That check is itself a host tool:
run it where xtask may be built locally, or under `fwaste-gaterun` once BD-028 lands.

```sh check
cargo fmt --all --check
cargo clippy --workspace --all-targets -j 1 -- -D warnings
cargo test --workspace -j 1
```

- `ingest/` is a separate workspace with its own `Cargo.lock` (ADR-SUB-02). Run the same checks there with
  `--manifest-path ingest/Cargo.toml`. Apply the same rule to `mcp/` and `oracle/` when they exist.
- Commit `Cargo.lock` with the change that moved it.
- Workspace lints forbid `unsafe` code.
- `registries/scope.toml` is the crate and dependency allowlist for each milestone (GATE-SCOPE-01). A crate or
  dependency it does not list fails the check. Amend the allowlist and the plan together, never one alone.

## End-to-end scripts and evidence

- **Where scripts live.** E2E scripts live in `tests/e2e/<gate>/` and run under `fwaste-gaterun e2e` once BD-028
  lands.
- **The step runner.** `python3 -I tests/e2e/harness.py step --gate GATE-… --bead BD-… --step NAME [--expect N]
  [--timeout SECS] -- COMMAND…` runs one step and prints its ADR-VER-04 line. A step that expects a refusal passes
  `--expect` with the refusal's exit code. `fwaste_verify::e2e::check_steps` is the schema check every log must pass.
- **The ADR-VER-04 log.** Each step emits one JSON line:

  ```json
  {"log":"ADR-VER-04","gate":"GATE-…","bead":"BD-…","run_id":"…","step":"…","command":"…","exit_code":0,
   "envelope_digest":"sha256:…","duration_ms":12,"refusal_codes":[],"next_actions":[]}
  ```

  A failing step prints its last envelope and the refusal's next action.
- **Exit codes** (§12): 0 ok, 2 usage, 3 refused by rule, 4 evidence insufficient, 5 missing input, 6 infeasible,
  7 not authorized, 8 verification failure, 9 outcome unknown.
- **Closing a bead (ADR-VER-05).** A bead closes only with a `GateRecord` id or a KA run id from `fwaste-gaterun`,
  checked by `fwaste-verify`. Until BD-028 and BD-021 have both closed, eligible bootstrap beads close on a
  hash-addressed bundle in `evidence/bootstrap/BD-xxx/`. The bundle holds the command, the log, the source revision
  and `MANIFEST.sha256`; check it with `cd evidence/bootstrap/BD-xxx && shasum -a 256 -c MANIFEST.sha256`. When
  BD-028 and BD-021 land, `fwaste-gaterun` reruns each bundle from a clean checkout, and BD-022 reopens any that
  fail.
- **Tests that create a git repository or a large tree.** Put it under `CARGO_TARGET_TMPDIR` and remove it on drop.
  On a worker the temp directory sits inside the synced project.

## Beads

```bash
br ready --json                         # unblocked work
bv --robot-triage                       # graph triage; never run bare `bv` (it opens a TUI)
br show fw-xxx --json                   # deliverable, closing evidence, plan text, tests, dependencies
br update fw-xxx --status in_progress   # claim before you start
br comments add fw-xxx "..."            # progress, blockers, evidence paths
br sync --flush-only                    # before committing .beads/
```

- **The plan governs; the beads are compiled from it.** To change a bead, change the plan. Then rebuild the plan and
  the beads:

  ```bash
  python3 planning/plan_tools/assemble.py
  cd planning/beads_gen && python3 gen.py && python3 coverage.py && python3 sync.py
  ```

  Never edit a bead body by hand.
- **Close only on evidence.** Close a bead with its evidence (see ADR-VER-05 above). Otherwise leave it open with a
  comment.
- **Commit and log each change.** Commit after each change, with a `CHANGELOG.md` entry. Messages start with the
  bead (`BD-011: ...`) and end with the co-author line your harness requires. The repository is public: no secrets,
  no operator data, no personal details.

## Layout

| Path | What |
|---|---|
| `Cargo.toml`, `crates/` | The main workspace: `xtask` and the M0 crates `fwaste-wire`, `-core`, `-ledger`, `-runtime`, `-sealer`, `-verify` and `-cli` (the `fwaste` binary) |
| `ingest/` | The separate `fwaste-ingest` and `fwaste-mirror` workspace |
| `registries/` | Scope, boundary, gate, KA, refusal and verb registries. The CLI grammar comes from `verbs.toml`. |
| `tests/e2e/` | End-to-end scripts per gate |
| `web/` | franken-waste.com: a Bun static site that runs `crates/fwaste-verify/examples/site_engine.rs` and its digital twins as WebAssembly. Rebuild the engine with `bun run wasm` after changing the Rust it calls. `web/data/` may hold only US federal data, cut by `web/src/extract.ts`. Never publish atlas files, state, FOIA or licensed records there. |
| `tools/week1_capture/` | The BD-000 day-1 public-data capture (`wget --warc`), its report and its anchoring |
| `evidence/bootstrap/` | Bootstrap closure bundles (ADR-VER-05) |
| `data/` | Local captures and mirrors (git-ignored and rch-ignored; back the WARCs up) |
| `planning/` | Plan sources, research, reviews and the bead compiler |
