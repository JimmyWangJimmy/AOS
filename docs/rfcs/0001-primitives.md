# RFC 0001: Core Primitives & Exact Wire Format

- **Status:** Implemented (`crates/aos-proto`)
- **TCB Dependency Policy:** Zero external third-party crates

## 1. The Five First-Class Primitives

AOS deliberately restricts its kernel substrate to **five orthogonal primitives**:

| Primitive | Role | Enforcement Point |
| :--- | :--- | :--- |
| `Cell` | Host-level isolation, quota, audit, and federation unit (1+ Supervisor, N Workers, 1 Gateway) | `aos-kernel` (`aosd`) |
| `Cap` | Unforgeable, attenuated, delegatable, revocable capability handle (`CapId` + `Rights` + `Scope` + `TTL` + `MaxDepth`) | `CapTable` in `aos-kernel` |
| `Channel` / `SharedBuf` | Lock-free shared-memory ring + zero-copy region for local IPC; authenticated framed stream for cross-Cell | `aos-ipc` / `aos-gateway` |
| `Sandbox` | Ephemeral execution environment for LLM-generated disposable code (zero ambient authority) | `aos-sandbox` (WASM/VM + OS MAC/namespaces) |
| `AuditChain` | Append-only SHA-256 hash-chained causal event log with Merkle root & tamper detection | `AuditLog` in `aos-kernel` |

## 2. Exact Wire Envelope (`FrameHeader`: Exactly 96 Bytes)

Every message crossing `SharedBuf` or `aos-gateway` begins with a fixed, little-endian, **96-byte** `#[repr(C)]` header verified strictly by byte offsets before any payload is touched.

> Note: Unlike unbounded vector clocks (which cannot fit in a fixed header), AOS embeds an 8-byte `causal_parent` event ID to construct an exact causal DAG without variable-length header blowup.

| Offset | Size (B) | Field | Description |
| :--- | :--- | :--- | :--- |
| `0` | `4` | `magic` | `0x414F5331` (`"AOS1"`) |
| `4` | `2` | `version` | Protocol version (`1`) |
| `6` | `2` | `flags` | Bitmask: `URGENT`, `ZERO_COPY_REF`, `TAINT_UNTRUSTED`, `LABEL_SECRET`, `REMOTE_PROXY` |
| `8` | `8` | `msg_id` | Idempotency key |
| `16` | `8` | `causal_parent` | Causal parent `audit_seq` / `msg_id` |
| `24` | `8` | `src_agent` | Source agent identifier (within Cell) |
| `32` | `8` | `dst_agent` | Destination agent or service identifier |
| `40` | `8` | `cap_id` | Capability handle authorizing this operation |
| `48` | `8` | `audit_seq` | Monotonic audit sequence stamped by `aos-kernel` |
| `56` | `4` | `ttl_ms` | Remaining time budget in milliseconds |
| `60` | `4` | `payload_len` | Payload length in bytes (0..=64 MiB) |
| `64` | `8` | `payload_off` | Offset into `SharedBuf` (when `ZERO_COPY_REF` is set) |
| `72` | `8` | `taint_mask` | 64-bit information-flow taint & confidentiality bitmask |
| `80` | `16` | `mac_tag` | Truncated HMAC-SHA256 authentication tag (mandatory across Cell boundaries) |
| **Total** | **96** | — | Verified at compile time via `const _: () = assert!(size_of::<FrameHeader>() == 96);` |

## 3. First-Class Failure & Degradation Outcomes

Every boundary call returns `Result<T, AosError>` where distributed and security failures are explicit data, never silent exceptions:

- `CapNotFound` / `CapRevoked` / `CapExpired`
- `InsufficientRights` / `ScopeViolation` / `DelegationDepthExceeded`
- `TaintPolicyBlocked` (Confused Deputy / exfiltration blocked at Gateway)
- `QuotaExceeded` / `SandboxTimeout`
- `RemoteTimeout` / `RemoteUnreachable` / `Degraded`
- `AuditTampered` / `InvalidFrame`
