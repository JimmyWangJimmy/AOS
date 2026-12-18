# RFC 0004: Cell Federation & Unified Local-to-Remote Capabilities

- **Status:** Implemented (`crates/aos-gateway`)

## 1. Principle: Do Not Fake Local Memory Across a Network

Distributed Shared Memory (DSM) hides latency gaps ($10^4\times$) and partial failures until production breaks. AOS instead exposes **one uniform `CapChannel` trait** for both local and remote capabilities:

```rust
pub trait CapChannel {
    fn invoke(&self, cap: CapId, req: InvokeRequest) -> Result<InvokeResponse, AosError>;
}
```

- **Single-Cell Mode (`LocalCellChannel`):** Direct in-memory / `SharedBuf` dispatch through `aos-kernel` (`CapTable` + `AuditChain`).
- **Multi-Cell Mode (`GatewayProxyChannel`):** Translates a local `ProxyCap` into an HMAC-SHA256 authenticated binary `FrameHeader` + payload over Cell-to-Cell network transport (`aos-gateway`), verified by the remote Cell's own `CapTable` and stamped with a cryptographic `ExecutionReceipt`.

## 2. Explicit Fault Semantics

When operating across Cells, `aos-gateway` models network realities honestly:
- **Network Partition / Link Loss** → `Err(AosError::RemoteUnreachable)`
- **RTT Exceeds `ttl_ms`** → `Err(AosError::RemoteTimeout)`
- **Remote Revocation** → Immediate `Err(AosError::CapRevoked)` via active push + bounded `revocation_ttl`

## 3. Verifiable Claim

The **exact same Supervisor + Worker Rust code** runs unchanged in:
1. Single-Cell local mode, and
2. Multi-Cell network mode with injected partition/timeout/revocation faults—proving zero application-layer rewrite when scaling from 1 host to N hosts.
