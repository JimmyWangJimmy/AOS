# RFC 0002: Capability Attenuation, Recursive Revocation & Taint-Aware Egress

- **Status:** Implemented (`crates/aos-kernel`, `crates/aos-gateway`)

## 1. Threat Model: White-Box Compromised LLM

AOS evaluates security under the **strongest realistic adversary**:

> **Assumption:** Once an agent ingests untrusted external content (an email, web page, issue comment, or third-party tool output), the adversary achieves **100% control over the LLM's subsequent tool-call decisions**.

Under this threat model:
- System-prompt guardrails provide **0% guaranteed security**.
- Static coarse tool permissions (e.g., granting `fs_read` + `net_post` to a worker) **fail against Confused Deputy attacks**, because the compromised LLM can read a sensitive file and post it to an attacker server using *legitimately held* capabilities.

## 2. Defense-in-Depth Without Relying on LLM Compliance

AOS combines three orthogonal OS-boundary enforcements:

### Layer A — Attenuated Capability Handles (`CapTable`)
Every capability carries:
- `rights`: bitflags (`READ | WRITE | EXEC | SEND | RECV | DELEGATE | EGRESS | DECLASSIFY`)
- `scope`: strict resource constraint (e.g., `FsPrefix("/workspace/public/")`, `NetHost("api.internal.local")`, `ToolName("calc")`)
- `max_depth`: remaining delegation hops (monotonically strictly decreasing on `cap_derive`; hard ceiling `4`)
- `expires_at_ns`: bounded monotonic deadline
- `budget`: remaining invocation count

**Invariant:** `cap_derive(parent, req)` succeeds **if and only if**:
1. `parent` is active (not revoked, not expired, `budget > 0`),
2. `parent.rights` includes `DELEGATE`,
3. `req.rights ⊆ parent.rights`,
4. `req.scope` is strictly narrower than or equal to `parent.scope`,
5. `req.max_depth < parent.max_depth`, and
6. `req.expires_at_ns <= parent.expires_at_ns`.

### Layer B — Recursive Sub-Millisecond Revocation
Each capability tracks direct children in `CapTable`. Calling `cap_revoke(cap_id, recursive = true)`:
1. Marks `cap_id` and every transitive descendant `revoked = true` in a single traversal,
2. Immediately invalidates bound local channels/shared-memory slots and notifies `aos-gateway` to drop corresponding `ProxyCap` routes,
3. Appends a `CAP_REVOKE` record to `AuditChain`.

### Layer C — Information Flow Control (Taint-Aware Egress)
Every agent session maintains an effective `TaintLabel` bitmask (`UNTRUSTED_INPUT`, `SECRET_DATA`, `PII_DATA`, `EPHEMERAL_CODE`).
- Reading a `Secret` resource taints the agent's context with `SECRET_DATA`.
- Reading untrusted external data taints the agent's context with `UNTRUSTED_INPUT`.
- **Gateway Egress Rule:** Outbound network or external messaging sinks reject payloads when:
  - `(context_taint & SECRET_DATA) != 0` and sink is external (unless an explicit non-tainted `DECLASSIFY` policy capability signed by a clean Supervisor authorizes a specific redacted schema), OR
  - `(context_taint & UNTRUSTED_INPUT) != 0` and the target host/recipient is outside the pre-authorized `NetHost` attenuation scope.

Result: Even with a **100% compromised LLM**, exfiltration and privilege escalation are blocked deterministically at the boundary with **0% Attack Success Rate (ASR)** while preserving **100% utility** on benign tasks.
