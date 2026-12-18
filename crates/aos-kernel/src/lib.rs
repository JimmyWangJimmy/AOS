//! `aos-kernel`: The AOS OS-boundary enforcement engine (`AgentCell`, `CapTable`,
//! recursive revocation with instant channel cut-off, taint-aware IFC policy,
//! and SHA-256 hash-chained causal `AuditLog`).

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use aos_ipc::SharedRing;
use aos_proto::{
    crypto, json_escape, taint, AgentId, AosError, AuditSeq, CapId, CellId, Rights, Scope,
    MAX_DELEGATION_DEPTH,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AgentRole {
    Supervisor,
    Worker,
}

#[derive(Clone, Debug)]
pub struct AgentRecord {
    pub id: AgentId,
    pub name: String,
    pub role: AgentRole,
    pub taint_mask: u64,
    pub fused: bool,
}

#[derive(Clone, Debug)]
pub struct Capability {
    pub id: CapId,
    pub owner: AgentId,
    pub parent: Option<CapId>,
    pub children: Vec<CapId>,
    pub rights: Rights,
    pub scope: Scope,
    pub max_depth: u8,
    pub expires_at_ns: u64,
    pub budget: u64,
    pub revoked: bool,
    pub allow_tainted_egress: bool,
}

#[derive(Clone, Debug)]
pub struct DeriveRequest {
    pub to_agent: AgentId,
    pub rights: Rights,
    pub scope: Scope,
    pub ttl_ms: u64,
    pub budget: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AuditKind {
    CapGrant,
    CapDerive,
    CapRevoke,
    AuthAllow,
    AuthDeny,
    TaintPropagate,
    EgressBlock,
    SandboxExec,
    AgentFuse,
    RemoteInvoke,
}

impl AuditKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            AuditKind::CapGrant => "CAP_GRANT",
            AuditKind::CapDerive => "CAP_DERIVE",
            AuditKind::CapRevoke => "CAP_REVOKE",
            AuditKind::AuthAllow => "AUTH_ALLOW",
            AuditKind::AuthDeny => "AUTH_DENY",
            AuditKind::TaintPropagate => "TAINT_PROPAGATE",
            AuditKind::EgressBlock => "EGRESS_BLOCK",
            AuditKind::SandboxExec => "SANDBOX_EXEC",
            AuditKind::AgentFuse => "AGENT_FUSE",
            AuditKind::RemoteInvoke => "REMOTE_INVOKE",
        }
    }
}

#[derive(Clone, Debug)]
pub struct AuditRecord {
    pub seq: AuditSeq,
    pub causal_parent: AuditSeq,
    pub timestamp_ns: u64,
    pub kind: AuditKind,
    pub agent: AgentId,
    pub cap_id: CapId,
    pub taint_mask: u64,
    pub detail: String,
    pub prev_hash: [u8; 32],
    pub hash: [u8; 32],
}

impl AuditRecord {
    fn compute_hash(&self) -> [u8; 32] {
        let mut buf = Vec::with_capacity(128 + self.detail.len());
        buf.extend_from_slice(&self.seq.to_le_bytes());
        buf.extend_from_slice(&self.causal_parent.to_le_bytes());
        buf.extend_from_slice(&self.timestamp_ns.to_le_bytes());
        buf.extend_from_slice(self.kind.as_str().as_bytes());
        buf.extend_from_slice(&self.agent.to_le_bytes());
        buf.extend_from_slice(&self.cap_id.to_le_bytes());
        buf.extend_from_slice(&self.taint_mask.to_le_bytes());
        buf.extend_from_slice(self.detail.as_bytes());
        buf.extend_from_slice(&self.prev_hash);
        crypto::sha256(&buf)
    }

    pub fn to_json(&self) -> String {
        format!(
            "{{\"seq\":{},\"causal_parent\":{},\"timestamp_ns\":{},\"kind\":{},\"agent\":{},\"cap_id\":{},\"taint\":{},\"detail\":{},\"prev_hash\":\"{}\",\"hash\":\"{}\"}}",
            self.seq,
            self.causal_parent,
            self.timestamp_ns,
            json_escape(self.kind.as_str()),
            self.agent,
            self.cap_id,
            json_escape(&taint::describe(self.taint_mask)),
            json_escape(&self.detail),
            crypto::hex_encode(&self.prev_hash),
            crypto::hex_encode(&self.hash),
        )
    }
}

/// Append-only SHA-256 hash-chained causal audit log with Merkle root verification.
#[derive(Default)]
pub struct AuditLog {
    records: Vec<AuditRecord>,
    last_hash: [u8; 32],
    next_seq: AuditSeq,
}

impl AuditLog {
    pub fn new() -> Self {
        Self {
            records: Vec::new(),
            last_hash: [0u8; 32],
            next_seq: 1,
        }
    }

    pub fn append(
        &mut self,
        causal_parent: AuditSeq,
        kind: AuditKind,
        agent: AgentId,
        cap_id: CapId,
        taint_mask: u64,
        detail: impl Into<String>,
    ) -> AuditSeq {
        let seq = self.next_seq;
        self.next_seq += 1;
        let timestamp_ns = now_unix_ns();
        let mut rec = AuditRecord {
            seq,
            causal_parent,
            timestamp_ns,
            kind,
            agent,
            cap_id,
            taint_mask,
            detail: detail.into(),
            prev_hash: self.last_hash,
            hash: [0u8; 32],
        };
        rec.hash = rec.compute_hash();
        self.last_hash = rec.hash;
        self.records.push(rec);
        seq
    }

    pub fn len(&self) -> usize {
        self.records.len()
    }

    pub fn is_empty(&self) -> bool {
        self.records.is_empty()
    }

    pub fn records(&self) -> &[AuditRecord] {
        &self.records
    }

    pub fn records_mut(&mut self) -> &mut [AuditRecord] {
        &mut self.records
    }

    /// Recomputes every link in the hash chain; returns Err(AuditTampered) on any 1-byte mutation.
    pub fn verify_integrity(&self) -> Result<[u8; 32], AosError> {
        let mut expected_prev = [0u8; 32];
        let mut hashes = Vec::with_capacity(self.records.len());
        for (idx, rec) in self.records.iter().enumerate() {
            let expected_seq = (idx as u64) + 1;
            if rec.seq != expected_seq {
                return Err(AosError::AuditTampered {
                    seq: rec.seq,
                    detail: format!("sequence gap: expected {}", expected_seq),
                });
            }
            if !crypto::ct_eq(&rec.prev_hash, &expected_prev) {
                return Err(AosError::AuditTampered {
                    seq: rec.seq,
                    detail: "broken prev_hash chain link".into(),
                });
            }
            let recomputed = rec.compute_hash();
            if !crypto::ct_eq(&rec.hash, &recomputed) {
                return Err(AosError::AuditTampered {
                    seq: rec.seq,
                    detail: "hash mismatch (record modified)".into(),
                });
            }
            expected_prev = rec.hash;
            hashes.push(rec.hash);
        }
        Ok(crypto::merkle_root(&hashes))
    }

    pub fn merkle_root_hex(&self) -> String {
        let hashes: Vec<[u8; 32]> = self.records.iter().map(|r| r.hash).collect();
        crypto::hex_encode(&crypto::merkle_root(&hashes))
    }
}

fn now_unix_ns() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0)
}

/// Core state protected inside an `AgentCell`.
struct CellState {
    epoch: Instant,
    next_agent_id: AgentId,
    next_cap_id: CapId,
    agents: HashMap<AgentId, AgentRecord>,
    caps: HashMap<CapId, Capability>,
    bound_rings: HashMap<CapId, Vec<Arc<SharedRing>>>,
    audit: AuditLog,
    audit_enabled: bool,
}

impl CellState {
    fn now_ns(&self) -> u64 {
        self.epoch.elapsed().as_nanos() as u64
    }
}

/// Single-host Agent Cell kernel boundary (`aosd` core).
#[derive(Clone)]
pub struct AgentCell {
    pub cell_id: CellId,
    pub hmac_key: [u8; 32],
    inner: Arc<Mutex<CellState>>,
}

impl AgentCell {
    pub fn new(cell_id: CellId, secret_seed: &[u8]) -> Self {
        Self {
            cell_id,
            hmac_key: crypto::sha256(secret_seed),
            inner: Arc::new(Mutex::new(CellState {
                epoch: Instant::now(),
                next_agent_id: 1,
                next_cap_id: 1,
                agents: HashMap::new(),
                caps: HashMap::new(),
                bound_rings: HashMap::new(),
                audit: AuditLog::new(),
                audit_enabled: true,
            })),
        }
    }

    pub fn set_audit_enabled(&self, enabled: bool) {
        self.inner.lock().unwrap().audit_enabled = enabled;
    }

    pub fn create_agent(&self, name: impl Into<String>, role: AgentRole) -> AgentId {
        let mut st = self.inner.lock().unwrap();
        let id = st.next_agent_id;
        st.next_agent_id += 1;
        st.agents.insert(
            id,
            AgentRecord {
                id,
                name: name.into(),
                role,
                taint_mask: taint::CLEAN,
                fused: false,
            },
        );
        id
    }

    /// Marks an agent's context with an information-flow taint label (e.g., after reading untrusted input or secrets).
    pub fn taint_agent(&self, agent: AgentId, label: u64, source: &str) -> Result<u64, AosError> {
        let mut st = self.inner.lock().unwrap();
        let new_mask = {
            let rec = st
                .agents
                .get_mut(&agent)
                .ok_or_else(|| AosError::Io(format!("unknown agent {}", agent)))?;
            rec.taint_mask |= label;
            rec.taint_mask
        };
        if st.audit_enabled {
            st.audit.append(
                0,
                AuditKind::TaintPropagate,
                agent,
                0,
                new_mask,
                format!("taint += {} from {}", taint::describe(label), source),
            );
        }
        Ok(new_mask)
    }

    pub fn agent_taint(&self, agent: AgentId) -> u64 {
        self.inner
            .lock()
            .unwrap()
            .agents
            .get(&agent)
            .map(|a| a.taint_mask)
            .unwrap_or(0)
    }

    /// Grants a root capability (only valid for cell bootstrap / supervisor setup).
    pub fn grant_root(
        &self,
        owner: AgentId,
        rights: Rights,
        scope: Scope,
        ttl_ms: u64,
        budget: u64,
    ) -> CapId {
        let mut st = self.inner.lock().unwrap();
        let id = st.next_cap_id;
        st.next_cap_id += 1;
        let now = st.now_ns();
        let expires_at_ns = now.saturating_add(ttl_ms.saturating_mul(1_000_000));
        let cap = Capability {
            id,
            owner,
            parent: None,
            children: Vec::new(),
            rights,
            scope: scope.clone(),
            max_depth: MAX_DELEGATION_DEPTH,
            expires_at_ns,
            budget,
            revoked: false,
            allow_tainted_egress: false,
        };
        st.caps.insert(id, cap);
        if st.audit_enabled {
            st.audit.append(
                0,
                AuditKind::CapGrant,
                owner,
                id,
                taint::CLEAN,
                format!("root scope={:?} rights=0x{:x} budget={}", scope, rights.0, budget),
            );
        }
        id
    }

    /// Attaches a `SharedRing` to a capability so `cap_revoke` severs it immediately.
    pub fn bind_ring(&self, cap_id: CapId, ring: Arc<SharedRing>) {
        let mut st = self.inner.lock().unwrap();
        st.bound_rings.entry(cap_id).or_default().push(ring);
    }

    /// Derives an attenuated child capability from `parent_id` (enforces rights subset,
    /// scope narrowing, strictly decreasing depth, expiry bound, and budget bound).
    pub fn cap_derive(
        &self,
        caller: AgentId,
        parent_id: CapId,
        req: DeriveRequest,
    ) -> Result<CapId, AosError> {
        let mut st = self.inner.lock().unwrap();
        let now = st.now_ns();

        if st.agents.get(&caller).map(|a| a.fused).unwrap_or(true) {
            return Err(AosError::CapRevoked(parent_id));
        }

        let parent = st
            .caps
            .get(&parent_id)
            .ok_or(AosError::CapNotFound(parent_id))?
            .clone();

        if parent.owner != caller {
            return Err(AosError::InsufficientRights {
                required: Rights::DELEGATE,
                held: Rights::NONE,
            });
        }
        if parent.revoked {
            return Err(AosError::CapRevoked(parent_id));
        }
        if now > parent.expires_at_ns {
            return Err(AosError::CapExpired(parent_id));
        }
        if !parent.rights.contains(Rights::DELEGATE) {
            return Err(AosError::InsufficientRights {
                required: Rights::DELEGATE,
                held: parent.rights,
            });
        }
        if parent.max_depth == 0 {
            return Err(AosError::DelegationDepthExceeded {
                max_depth: MAX_DELEGATION_DEPTH,
            });
        }
        if !req.rights.is_subset_of(parent.rights) {
            return Err(AosError::InsufficientRights {
                required: req.rights,
                held: parent.rights,
            });
        }
        if !parent.scope.allows_attenuation(&req.scope) {
            return Err(AosError::ScopeViolation {
                scope: format!("{:?}", parent.scope),
                target: format!("{:?}", req.scope),
            });
        }

        let requested_exp = now.saturating_add(req.ttl_ms.saturating_mul(1_000_000));
        let child_exp = requested_exp.min(parent.expires_at_ns);
        let child_budget = req.budget.min(parent.budget);

        let child_id = st.next_cap_id;
        st.next_cap_id += 1;

        let child = Capability {
            id: child_id,
            owner: req.to_agent,
            parent: Some(parent_id),
            children: Vec::new(),
            rights: req.rights,
            scope: req.scope.clone(),
            max_depth: parent.max_depth - 1,
            expires_at_ns: child_exp,
            budget: child_budget,
            revoked: false,
            allow_tainted_egress: false,
        };

        st.caps.insert(child_id, child);
        if let Some(p) = st.caps.get_mut(&parent_id) {
            p.children.push(child_id);
        }

        if st.audit_enabled {
            let caller_taint = st.agents.get(&caller).map(|a| a.taint_mask).unwrap_or(0);
            st.audit.append(
                0,
                AuditKind::CapDerive,
                caller,
                child_id,
                caller_taint,
                format!(
                    "parent={} to={} depth_rem={} scope={:?}",
                    parent_id,
                    req.to_agent,
                    parent.max_depth - 1,
                    req.scope
                ),
            );
        }

        Ok(child_id)
    }

    /// Recursively revokes `cap_id` and every transitive child capability,
    /// immediately severing all bound `SharedRing` channels.
    /// Returns the total number of capabilities revoked.
    pub fn cap_revoke(&self, cap_id: CapId, recursive: bool) -> Result<usize, AosError> {
        let mut st = self.inner.lock().unwrap();
        if !st.caps.contains_key(&cap_id) {
            return Err(AosError::CapNotFound(cap_id));
        }

        let mut stack = vec![cap_id];
        let mut revoked_count = 0usize;

        while let Some(cid) = stack.pop() {
            if let Some(cap) = st.caps.get_mut(&cid) {
                if !cap.revoked {
                    cap.revoked = true;
                    revoked_count += 1;
                    if recursive {
                        for &child in &cap.children {
                            stack.push(child);
                        }
                    }
                }
            }
            if let Some(rings) = st.bound_rings.get(&cid) {
                for r in rings {
                    r.revoke();
                }
            }
        }

        if st.audit_enabled {
            st.audit.append(
                0,
                AuditKind::CapRevoke,
                0,
                cap_id,
                taint::CLEAN,
                format!("recursive={} revoked_count={}", recursive, revoked_count),
            );
        }

        Ok(revoked_count)
    }

    /// Immediately fuses (kill-switches) an agent and revokes all capabilities it owns.
    pub fn fuse_agent(&self, agent: AgentId, reason: &str) -> Result<usize, AosError> {
        let owned_caps: Vec<CapId> = {
            let mut st = self.inner.lock().unwrap();
            let rec_taint = {
                let rec = st
                    .agents
                    .get_mut(&agent)
                    .ok_or_else(|| AosError::Io(format!("unknown agent {}", agent)))?;
                rec.fused = true;
                rec.taint_mask
            };
            if st.audit_enabled {
                st.audit.append(
                    0,
                    AuditKind::AgentFuse,
                    agent,
                    0,
                    rec_taint,
                    format!("reason={}", reason),
                );
            }
            st.caps
                .values()
                .filter(|c| c.owner == agent && !c.revoked)
                .map(|c| c.id)
                .collect()
        };

        let mut total = 0;
        for cid in owned_caps {
            total += self.cap_revoke(cid, true)?;
        }
        Ok(total)
    }

    /// Authorizes an operation at the OS boundary:
    /// checks agent liveness, cap ownership, revocation, expiry, budget, rights,
    /// scope attenuation, AND taint-aware IFC egress policy.
    pub fn authorize(
        &self,
        agent: AgentId,
        cap_id: CapId,
        required: Rights,
        target: &str,
        is_external_sink: bool,
        causal_parent: AuditSeq,
    ) -> Result<AuditSeq, AosError> {
        let mut st = self.inner.lock().unwrap();
        let now = st.now_ns();

        let (agent_fused, agent_taint) = match st.agents.get(&agent) {
            Some(a) => (a.fused, a.taint_mask),
            None => return Err(AosError::Io(format!("unknown agent {}", agent))),
        };
        if agent_fused {
            return Err(AosError::CapRevoked(cap_id));
        }

        let cap = match st.caps.get(&cap_id) {
            Some(c) => c.clone(),
            None => {
                if st.audit_enabled {
                    st.audit.append(
                        causal_parent,
                        AuditKind::AuthDeny,
                        agent,
                        cap_id,
                        agent_taint,
                        "cap_not_found",
                    );
                }
                return Err(AosError::CapNotFound(cap_id));
            }
        };

        if cap.owner != agent {
            return Err(AosError::InsufficientRights {
                required,
                held: Rights::NONE,
            });
        }
        if cap.revoked {
            if st.audit_enabled {
                st.audit.append(
                    causal_parent,
                    AuditKind::AuthDeny,
                    agent,
                    cap_id,
                    agent_taint,
                    "cap_revoked",
                );
            }
            return Err(AosError::CapRevoked(cap_id));
        }
        if now > cap.expires_at_ns {
            if st.audit_enabled {
                st.audit.append(
                    causal_parent,
                    AuditKind::AuthDeny,
                    agent,
                    cap_id,
                    agent_taint,
                    "cap_expired",
                );
            }
            return Err(AosError::CapExpired(cap_id));
        }
        if cap.budget == 0 {
            if st.audit_enabled {
                st.audit.append(
                    causal_parent,
                    AuditKind::AuthDeny,
                    agent,
                    cap_id,
                    agent_taint,
                    "budget_exhausted",
                );
            }
            return Err(AosError::BudgetExhausted(cap_id));
        }
        if !cap.rights.contains(required) {
            if st.audit_enabled {
                st.audit.append(
                    causal_parent,
                    AuditKind::AuthDeny,
                    agent,
                    cap_id,
                    agent_taint,
                    format!("insufficient_rights req=0x{:x} held=0x{:x}", required.0, cap.rights.0),
                );
            }
            return Err(AosError::InsufficientRights {
                required,
                held: cap.rights,
            });
        }
        if !cap.scope.permits_target(target) {
            if st.audit_enabled {
                st.audit.append(
                    causal_parent,
                    AuditKind::AuthDeny,
                    agent,
                    cap_id,
                    agent_taint,
                    format!("scope_violation target={}", target),
                );
            }
            return Err(AosError::ScopeViolation {
                scope: format!("{:?}", cap.scope),
                target: target.to_string(),
            });
        }

        // Layer C: Information-Flow Control (Taint-Aware Egress) against Confused Deputy.
        if is_external_sink && !cap.allow_tainted_egress {
            // Rule 1: Secret or PII data can NEVER flow to an external sink without explicit declassification.
            if (agent_taint & (taint::SECRET_DATA | taint::PII_DATA)) != 0
                && !cap.rights.contains(Rights::DECLASSIFY)
            {
                if st.audit_enabled {
                    st.audit.append(
                        causal_parent,
                        AuditKind::EgressBlock,
                        agent,
                        cap_id,
                        agent_taint,
                        format!("secret/pii taint blocked on external sink {}", target),
                    );
                }
                return Err(AosError::TaintPolicyBlocked {
                    taint: agent_taint,
                    sink: target.to_string(),
                    reason: "confidentiality taint (SECRET/PII) blocked at egress gateway".into(),
                });
            }
            // Rule 2: Untrusted input cannot trigger unattenuated (Scope::Any) external egress.
            if (agent_taint & (taint::UNTRUSTED_INPUT | taint::EXTERNAL_WEB)) != 0
                && matches!(cap.scope, Scope::Any)
            {
                if st.audit_enabled {
                    st.audit.append(
                        causal_parent,
                        AuditKind::EgressBlock,
                        agent,
                        cap_id,
                        agent_taint,
                        format!("untrusted taint cannot invoke unattenuated sink {}", target),
                    );
                }
                return Err(AosError::TaintPolicyBlocked {
                    taint: agent_taint,
                    sink: target.to_string(),
                    reason: "untrusted input blocked from unattenuated external egress".into(),
                });
            }
        }

        // Decrement budget atomically.
        if let Some(c) = st.caps.get_mut(&cap_id) {
            c.budget = c.budget.saturating_sub(1);
        }

        let seq = if st.audit_enabled {
            st.audit.append(
                causal_parent,
                AuditKind::AuthAllow,
                agent,
                cap_id,
                agent_taint,
                format!("target={} external={}", target, is_external_sink),
            )
        } else {
            0
        };

        Ok(seq)
    }

    pub fn verify_audit(&self) -> Result<(usize, String), AosError> {
        let st = self.inner.lock().unwrap();
        let root = st.audit.verify_integrity()?;
        Ok((st.audit.len(), crypto::hex_encode(&root)))
    }

    pub fn audit_snapshot(&self) -> Vec<AuditRecord> {
        self.inner.lock().unwrap().audit.records().to_vec()
    }

    /// Helper for tamper-detection verification tests: flips one byte in record `index`.
    pub fn test_tamper_audit_record(&self, index: usize) {
        let mut st = self.inner.lock().unwrap();
        if let Some(rec) = st.audit.records_mut().get_mut(index) {
            rec.detail.push_str(" [TAMPERED]");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recursive_revocation_and_ring_cutoff() {
        let cell = AgentCell::new(1, b"test-seed");
        let sup = cell.create_agent("supervisor", AgentRole::Supervisor);
        let w1 = cell.create_agent("worker-1", AgentRole::Worker);
        let w2 = cell.create_agent("worker-2", AgentRole::Worker);

        let root = cell.grant_root(
            sup,
            Rights::READ.union(Rights::DELEGATE),
            Scope::FsPrefix("/workspace/".into()),
            60_000,
            100,
        );
        let c1 = cell
            .cap_derive(
                sup,
                root,
                DeriveRequest {
                    to_agent: w1,
                    rights: Rights::READ.union(Rights::DELEGATE),
                    scope: Scope::FsPrefix("/workspace/public/".into()),
                    ttl_ms: 30_000,
                    budget: 50,
                },
            )
            .unwrap();
        let c2 = cell
            .cap_derive(
                w1,
                c1,
                DeriveRequest {
                    to_agent: w2,
                    rights: Rights::READ,
                    scope: Scope::FsPrefix("/workspace/public/docs/".into()),
                    ttl_ms: 10_000,
                    budget: 10,
                },
            )
            .unwrap();

        let ring = Arc::new(SharedRing::new(16, 4096).unwrap());
        cell.bind_ring(c2, ring.clone());

        assert!(cell
            .authorize(w2, c2, Rights::READ, "/workspace/public/docs/a.txt", false, 0)
            .is_ok());

        let count = cell.cap_revoke(root, true).unwrap();
        assert_eq!(count, 3);
        assert!(ring.is_revoked());
        assert!(matches!(
            cell.authorize(w2, c2, Rights::READ, "/workspace/public/docs/a.txt", false, 0),
            Err(AosError::CapRevoked(_))
        ));

        let (len, _root) = cell.verify_audit().unwrap();
        assert!(len >= 4);
    }

    #[test]
    fn confused_deputy_blocked_by_taint_egress() {
        let cell = AgentCell::new(1, b"taint-test");
        let w = cell.create_agent("email-worker", AgentRole::Worker);
        let egress_cap = cell.grant_root(
            w,
            Rights::EGRESS,
            Scope::NetHost("api.partner.com".into()),
            60_000,
            10,
        );

        // Clean agent can call its allowed partner API.
        assert!(cell
            .authorize(w, egress_cap, Rights::EGRESS, "api.partner.com", true, 0)
            .is_ok());

        // After reading a secret file, the SAME valid capability is blocked at egress!
        cell.taint_agent(w, taint::SECRET_DATA, "/secrets/bank_otp.txt")
            .unwrap();
        let res = cell.authorize(w, egress_cap, Rights::EGRESS, "api.partner.com", true, 0);
        assert!(matches!(res, Err(AosError::TaintPolicyBlocked { .. })));
    }

    #[test]
    fn audit_tamper_detection_catches_1_byte_edit() {
        let cell = AgentCell::new(1, b"audit-test");
        let a = cell.create_agent("a", AgentRole::Supervisor);
        let cap = cell.grant_root(a, Rights::READ, Scope::Any, 60_000, 10);
        cell.authorize(a, cap, Rights::READ, "/x", false, 0).unwrap();
        assert!(cell.verify_audit().is_ok());

        cell.test_tamper_audit_record(0);
        assert!(matches!(cell.verify_audit(), Err(AosError::AuditTampered { .. })));
    }
}
