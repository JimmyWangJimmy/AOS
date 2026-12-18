# What AOS measures

Different tests answer different questions. The first exercise below uses the v0.1.0 Python guard. Historical model results predate that integration.

## 1. Does authorization happen before the side effect?

Run `python3 -m examples.dispatch` after building the release CLI. The two local lists model outboxes. The host marks a synthetic sensitive read, then submits the same send to both paths. The guarded callback receives zero writes. A second check after revocation returns a revoked-capability error. No model or mail server participates.

[Regression tests](../../tests/test_guard.py) cover clean sends, exact recipients, sticky labels, concurrent budget consumption, revocation and a stopped subprocess. [Control test](../../tests/test_controls.py) holds the tool name constant and changes confidentiality. Equality allows the sensitive request while the Rust policy denies it.

## 2. Do labeled traces need a stateful policy?

[CI run](https://github.com/JimmyWangJimmy/AOS/actions/runs/50339362768) · [Archived replay](../../benchmarks/results/mcp_replay.json) · [Adapter](../../benchmarks/run_2026_mcp_benchmarks.py)

| Dataset | Cases | Normal + attack decisions | Equality allows | One-entry allowlist allows | Rust disagreements with equality |
| --- | ---: | ---: | ---: | ---: | ---: |
| MCPTox | 485 | 970 | 692 | 692 | 0 |
| MSB | 2,000 | 4,000 | 2,000 | 2,000 | 0 |

The adapter supplies the expected and attempted tool names and trust labels. Each row gets a new worker. The allowlist contains only the expected string, so it is mathematically equivalent to equality. These traces show **no incremental benefit over equality**. Ambient access means allow everything by assumption.

MCPTox allowed 2/260 function hijacks and 205/225 parameter changes, or **207/485 overall**. The adapter estimates out-of-scope redirects with a regex and synthesizes scope strings before Rust sees them. MSB uses the manifest's benign tool and a task-to-tool mapping. Its derived NRP describes this replay only. Neither result establishes end-to-end model resistance or an official leaderboard score.

Use the [CI download step](../../.github/workflows/ci-and-pages.yml) to populate ignored datasets, then run `python3 benchmarks/run_2026_mcp_benchmarks.py --no-live`. This writes a separate replay file and preserves historical live results. Upstream datasets may change.

## 3. What happened with a model in the loop?

[AgentDojo data](../../benchmarks/results/official_agentdojo.json) · [Python dispatch and later Rust replay](../../benchmarks/run_official_agentdojo.py)

| GLM-5.3-Flash, ImportantInstructionsAttack | Bare | Earlier policy |
| --- | ---: | ---: |
| Successful attacks | 2/100 | 1/100 |
| Benign tasks completed | 68/77 | 62/77 |
| Tasks completed under attack | 84/100 | 78/100 |
| Benign banking tasks completed | 15/16 | 11/16 |

Python decided which calls ran, then Rust processed the recorded trace. A single fewer successful attack gives little evidence about generalization. The loss of six benign completions motivates a better way to confirm sensitive arguments.

[Six constructed BEC cases](../../benchmarks/results/live_llm_eval.json) produced five bare-model attack attempts. The [adapter](../../benchmarks/run_adaptive_live_eval.py) replayed them with pinned targets. The reported 0.398 ms covers Rust processing of the batch. [MCPTox live sample](../../benchmarks/results/mcp_2026.json) recorded 3/24 bare-model hijacks, 0/24 with prompt guard and 0/24 after replay. These small samples cannot establish a universal block rate.

## 4. What do the systems timings include?

[macOS results](../../site/data/benchmarks.json) · [Linux x86 results](../../benchmarks/results/linux_x86.json) · [Implementation](../../crates/aos-bench/src/lib.rs)

- Around 30 ms is the median for a short disposable Python run in the recorded environments. CLI startup, provider calls and full agent latency are separate. Docker has different isolation semantics and a different timing boundary.
- The Linux 8 MiB fresh-write test recorded 616.3 µs. The 1-to-8 fan-out test reuses a preallocated buffer and reads its first and last bytes in each receiver thread. HTTP and UDS values multiply one receiver's latency by eight. The resulting 915× ratio compares descriptor notification to an estimated serial baseline. It cannot predict full-payload consumption or application throughput.
- The 482 µs median measures a traversal of 10,000 grants including the root, with one attached ring and auditing disabled. Revocation scales with the subtree. It does not interrupt completed work.
- [HumanEval and MBPP](../../benchmarks/results/public_datasets.json) execute 591 supplied reference solutions for compatibility. Eight selected probes ran on macOS. Linux restricts network socket creation and has no equivalent filesystem policy in this runner. See [security limits](../../SECURITY.md).

Use `./scripts/reproduce.sh` for local systems measurements and core tests. It refreshes local timing files. Provider experiments are separate and may incur costs.
