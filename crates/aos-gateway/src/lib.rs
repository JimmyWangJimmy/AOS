//! `aos-gateway`: Unified local-to-remote `CapChannel` abstraction (RFC 0004).
//!
//! Identical agent code invokes `CapChannel::invoke(...)` whether the target
//! service resides in the local `AgentCell` or on a remote `AgentCell` reached
//! via an HMAC-SHA256 authenticated binary gateway with explicit fault semantics.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use aos_kernel::AgentCell;
use aos_proto::{
    crypto, flags, AgentId, AosError, AuditSeq, CapId, CellId, FrameHeader, Rights,
};

#[derive(Clone, Debug)]
pub struct InvokeRequest {
    pub msg_id: u64,
    pub causal_parent: AuditSeq,
    pub caller: AgentId,
    pub target: String,
    pub required_rights: Rights,
    pub is_external_sink: bool,
    pub ttl_ms: u32,
    pub payload: Vec<u8>,
}

#[derive(Clone, Debug)]
pub struct InvokeResponse {
    pub audit_seq: AuditSeq,
    pub payload: Vec<u8>,
    pub receipt_mac_hex: String,
    pub latency_us: u64,
    pub via_remote_gateway: bool,
}

/// Uniform capability invocation interface shared identically by single-Cell and multi-Cell code.
pub trait CapChannel {
    fn invoke(&self, cap_id: CapId, req: InvokeRequest) -> Result<InvokeResponse, AosError>;
}

/// Service handler executed after OS-boundary capability & taint checks succeed.
pub type ServiceHandler = Arc<dyn Fn(&str, &[u8]) -> Vec<u8> + Send + Sync>;

/// Single-Cell local implementation of `CapChannel`.
pub struct LocalCellChannel {
    cell: AgentCell,
    handler: ServiceHandler,
}

impl LocalCellChannel {
    pub fn new(cell: AgentCell, handler: ServiceHandler) -> Self {
        Self { cell, handler }
    }
}

impl CapChannel for LocalCellChannel {
    fn invoke(&self, cap_id: CapId, req: InvokeRequest) -> Result<InvokeResponse, AosError> {
        let start = Instant::now();
        let audit_seq = self.cell.authorize(
            req.caller,
            cap_id,
            req.required_rights,
            &req.target,
            req.is_external_sink,
            req.causal_parent,
        )?;
        let out = (self.handler)(&req.target, &req.payload);
        let receipt = crypto::hmac_sha256(&self.cell.hmac_key, &out);
        Ok(InvokeResponse {
            audit_seq,
            payload: out,
            receipt_mac_hex: crypto::hex_encode(&receipt[..16]),
            latency_us: start.elapsed().as_micros() as u64,
            via_remote_gateway: false,
        })
    }
}

/// Fault injection controls for verifying honest distributed degradation.
#[derive(Clone, Default)]
pub struct FaultInjector {
    pub partition: Arc<AtomicBool>,
    pub extra_delay_ms: Arc<AtomicU64>,
}

impl FaultInjector {
    pub fn set_partition(&self, active: bool) {
        self.partition.store(active, Ordering::Release);
    }

    pub fn set_delay_ms(&self, ms: u64) {
        self.extra_delay_ms.store(ms, Ordering::Release);
    }
}

/// Remote Cell Gateway listener speaking authenticated 96-byte `FrameHeader` binary frames.
pub struct CellGatewayServer {
    pub addr: SocketAddr,
    pub cell_id: CellId,
    shutdown: Arc<AtomicBool>,
    handle: Option<thread::JoinHandle<()>>,
}

impl CellGatewayServer {
    pub fn start(
        cell: AgentCell,
        shared_federation_key: [u8; 32],
        handler: ServiceHandler,
        faults: FaultInjector,
    ) -> Result<Self, AosError> {
        let listener = TcpListener::bind("127.0.0.1:0")
            .map_err(|e| AosError::Io(format!("gateway bind: {}", e)))?;
        listener
            .set_nonblocking(true)
            .map_err(|e| AosError::Io(e.to_string()))?;
        let addr = listener.local_addr().map_err(|e| AosError::Io(e.to_string()))?;
        let shutdown = Arc::new(AtomicBool::new(false));
        let shutdown_bg = shutdown.clone();
        let cell_id = cell.cell_id;

        let handle = thread::spawn(move || {
            while !shutdown_bg.load(Ordering::Acquire) {
                match listener.accept() {
                    Ok((mut stream, _)) => {
                        let _ = stream.set_nonblocking(false);
                        let _ = stream.set_nodelay(true);
                        let _ = handle_conn(
                            &mut stream,
                            &cell,
                            &shared_federation_key,
                            &handler,
                            &faults,
                        );
                    }
                    Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(1));
                    }
                    Err(_) => break,
                }
            }
        });

        Ok(Self {
            addr,
            cell_id,
            shutdown,
            handle: Some(handle),
        })
    }
}

impl Drop for CellGatewayServer {
    fn drop(&mut self) {
        self.shutdown.store(true, Ordering::Release);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

fn handle_conn(
    stream: &mut TcpStream,
    cell: &AgentCell,
    fed_key: &[u8; 32],
    handler: &ServiceHandler,
    faults: &FaultInjector,
) -> Result<(), AosError> {
    let mut hdr_buf = [0u8; FrameHeader::SIZE];
    stream
        .read_exact(&mut hdr_buf)
        .map_err(|e| AosError::Io(e.to_string()))?;
    let hdr = FrameHeader::from_bytes(&hdr_buf)?;

    let mut body = vec![0u8; hdr.payload_len as usize];
    stream
        .read_exact(&mut body)
        .map_err(|e| AosError::Io(e.to_string()))?;

    if !hdr.verify_mac(fed_key, &body) {
        return write_status_response(stream, 4, b"bad_mac", 0, fed_key);
    }

    let delay = faults.extra_delay_ms.load(Ordering::Acquire);
    if delay > 0 {
        thread::sleep(Duration::from_millis(delay));
    }

    // Body wire layout: [rights: u32][external: u8][target_len: u16][target bytes][payload bytes]
    if body.len() < 7 {
        return write_status_response(stream, 4, b"malformed_body", 0, fed_key);
    }
    let rights = Rights(u32::from_le_bytes(body[0..4].try_into().unwrap()));
    let is_external = body[4] != 0;
    let target_len = u16::from_le_bytes(body[5..7].try_into().unwrap()) as usize;
    if body.len() < 7 + target_len {
        return write_status_response(stream, 4, b"malformed_target", 0, fed_key);
    }
    let target = String::from_utf8_lossy(&body[7..7 + target_len]).to_string();
    let payload = &body[7 + target_len..];

    match cell.authorize(
        hdr.src_agent,
        hdr.cap_id,
        rights,
        &target,
        is_external,
        hdr.causal_parent,
    ) {
        Ok(audit_seq) => {
            let resp_bytes = (handler)(&target, payload);
            write_status_response(stream, 0, &resp_bytes, audit_seq, fed_key)
        }
        Err(AosError::CapRevoked(_)) => {
            write_status_response(stream, 1, b"cap_revoked", 0, fed_key)
        }
        Err(AosError::TaintPolicyBlocked { reason, .. }) => {
            write_status_response(stream, 2, reason.as_bytes(), 0, fed_key)
        }
        Err(e) => write_status_response(stream, 3, format!("{:?}", e).as_bytes(), 0, fed_key),
    }
}

fn write_status_response(
    stream: &mut TcpStream,
    status: u8,
    payload: &[u8],
    audit_seq: AuditSeq,
    fed_key: &[u8; 32],
) -> Result<(), AosError> {
    let mut body = Vec::with_capacity(1 + payload.len());
    body.push(status);
    body.extend_from_slice(payload);

    let mut hdr = FrameHeader::new(0, 0, 0, 0, 0, body.len() as u32);
    hdr.flags = flags::REMOTE_PROXY;
    hdr.audit_seq = audit_seq;
    hdr.sign(fed_key, &body);

    stream
        .write_all(&hdr.to_bytes())
        .and_then(|_| stream.write_all(&body))
        .map_err(|e| AosError::Io(e.to_string()))
}

/// Multi-Cell client proxy implementing the EXACT SAME `CapChannel` trait over network transport.
pub struct GatewayProxyChannel {
    pub local_cell: AgentCell,
    pub remote_cell_id: CellId,
    pub remote_addr: SocketAddr,
    pub shared_federation_key: [u8; 32],
    pub remote_cap_id: CapId,
    pub remote_agent_id: AgentId,
    pub faults: FaultInjector,
}

impl CapChannel for GatewayProxyChannel {
    fn invoke(&self, local_proxy_cap: CapId, req: InvokeRequest) -> Result<InvokeResponse, AosError> {
        let start = Instant::now();

        // 1. Local Cell boundary check (revocation / taint / local quota enforced before egress).
        let local_seq = self.local_cell.authorize(
            req.caller,
            local_proxy_cap,
            req.required_rights,
            &req.target,
            req.is_external_sink,
            req.causal_parent,
        )?;

        // 2. Network partition simulation / honest failure.
        if self.faults.partition.load(Ordering::Acquire) {
            return Err(AosError::RemoteUnreachable {
                peer_cell: self.remote_cell_id,
                detail: "network partition injected".into(),
            });
        }

        // 3. Connect & send authenticated 96-byte binary FrameHeader + body.
        let timeout = Duration::from_millis(req.ttl_ms as u64);
        let mut stream = TcpStream::connect_timeout(&self.remote_addr, timeout).map_err(|e| {
            AosError::RemoteUnreachable {
                peer_cell: self.remote_cell_id,
                detail: e.to_string(),
            }
        })?;
        let _ = stream.set_nodelay(true);
        let _ = stream.set_read_timeout(Some(timeout));
        let _ = stream.set_write_timeout(Some(timeout));

        let target_bytes = req.target.as_bytes();
        let mut body = Vec::with_capacity(7 + target_bytes.len() + req.payload.len());
        body.extend_from_slice(&req.required_rights.0.to_le_bytes());
        body.push(if req.is_external_sink { 1 } else { 0 });
        body.extend_from_slice(&(target_bytes.len() as u16).to_le_bytes());
        body.extend_from_slice(target_bytes);
        body.extend_from_slice(&req.payload);

        let mut hdr = FrameHeader::new(
            req.msg_id,
            local_seq,
            self.remote_agent_id,
            0,
            self.remote_cap_id,
            body.len() as u32,
        );
        hdr.flags = flags::REMOTE_PROXY;
        hdr.ttl_ms = req.ttl_ms;
        hdr.taint_mask = self.local_cell.agent_taint(req.caller);
        hdr.sign(&self.shared_federation_key, &body);

        stream
            .write_all(&hdr.to_bytes())
            .and_then(|_| stream.write_all(&body))
            .map_err(|e| AosError::RemoteUnreachable {
                peer_cell: self.remote_cell_id,
                detail: e.to_string(),
            })?;

        let mut resp_hdr_buf = [0u8; FrameHeader::SIZE];
        stream.read_exact(&mut resp_hdr_buf).map_err(|e| {
            if e.kind() == std::io::ErrorKind::WouldBlock
                || e.kind() == std::io::ErrorKind::TimedOut
            {
                AosError::RemoteTimeout {
                    peer_cell: self.remote_cell_id,
                    ttl_ms: req.ttl_ms,
                }
            } else {
                AosError::RemoteUnreachable {
                    peer_cell: self.remote_cell_id,
                    detail: e.to_string(),
                }
            }
        })?;
        let resp_hdr = FrameHeader::from_bytes(&resp_hdr_buf)?;
        let mut resp_body = vec![0u8; resp_hdr.payload_len as usize];
        stream
            .read_exact(&mut resp_body)
            .map_err(|e| AosError::Io(e.to_string()))?;

        if !resp_hdr.verify_mac(&self.shared_federation_key, &resp_body) {
            return Err(AosError::InvalidFrame("remote gateway MAC verification failed".into()));
        }
        if resp_body.is_empty() {
            return Err(AosError::InvalidFrame("empty gateway response".into()));
        }

        match resp_body[0] {
            0 => Ok(InvokeResponse {
                audit_seq: resp_hdr.audit_seq,
                payload: resp_body[1..].to_vec(),
                receipt_mac_hex: crypto::hex_encode(&resp_hdr.mac_tag),
                latency_us: start.elapsed().as_micros() as u64,
                via_remote_gateway: true,
            }),
            1 => Err(AosError::CapRevoked(self.remote_cap_id)),
            2 => Err(AosError::TaintPolicyBlocked {
                taint: hdr.taint_mask,
                sink: req.target,
                reason: String::from_utf8_lossy(&resp_body[1..]).to_string(),
            }),
            _ => Err(AosError::Degraded(
                String::from_utf8_lossy(&resp_body[1..]).to_string(),
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aos_kernel::AgentRole;
    use aos_proto::Scope;

    /// Identical agent workflow function used for BOTH single-Cell and multi-Cell tests.
    fn run_same_agent_workflow<C: CapChannel>(
        chan: &C,
        caller: AgentId,
        cap: CapId,
        ttl_ms: u32,
    ) -> Result<String, AosError> {
        let resp = chan.invoke(
            cap,
            InvokeRequest {
                msg_id: 1,
                causal_parent: 0,
                caller,
                target: "summarize".into(),
                required_rights: Rights::EXEC,
                is_external_sink: false,
                ttl_ms,
                payload: b"hello world".to_vec(),
            },
        )?;
        Ok(String::from_utf8_lossy(&resp.payload).to_string())
    }

    #[test]
    fn identical_code_single_cell_vs_multi_cell_with_faults() {
        let handler: ServiceHandler = Arc::new(|target, payload| {
            format!("ok:{}:{}", target, String::from_utf8_lossy(payload)).into_bytes()
        });

        // 1. Single-Cell local execution.
        let cell_a = AgentCell::new(1, b"cell-a");
        let sup_a = cell_a.create_agent("sup-a", AgentRole::Supervisor);
        let cap_local = cell_a.grant_root(sup_a, Rights::EXEC, Scope::Tool("summarize".into()), 60_000, 100);
        let local_chan = LocalCellChannel::new(cell_a.clone(), handler.clone());
        let out_local = run_same_agent_workflow(&local_chan, sup_a, cap_local, 1000).unwrap();
        assert_eq!(out_local, "ok:summarize:hello world");

        // 2. Multi-Cell network execution using the EXACT SAME workflow function.
        let cell_b = AgentCell::new(2, b"cell-b");
        let worker_b = cell_b.create_agent("worker-b", AgentRole::Worker);
        let cap_remote = cell_b.grant_root(worker_b, Rights::EXEC, Scope::Tool("summarize".into()), 60_000, 100);
        let fed_key = crypto::sha256(b"federation-shared-secret");
        let faults = FaultInjector::default();
        let server = CellGatewayServer::start(cell_b.clone(), fed_key, handler, faults.clone()).unwrap();

        let proxy_chan = GatewayProxyChannel {
            local_cell: cell_a.clone(),
            remote_cell_id: 2,
            remote_addr: server.addr,
            shared_federation_key: fed_key,
            remote_cap_id: cap_remote,
            remote_agent_id: worker_b,
            faults: faults.clone(),
        };

        let out_remote = run_same_agent_workflow(&proxy_chan, sup_a, cap_local, 1000).unwrap();
        assert_eq!(out_remote, out_local);

        // 3. Inject network partition -> explicit RemoteUnreachable.
        faults.set_partition(true);
        assert!(matches!(
            run_same_agent_workflow(&proxy_chan, sup_a, cap_local, 500),
            Err(AosError::RemoteUnreachable { peer_cell: 2, .. })
        ));
        faults.set_partition(false);

        // 4. Inject delay > TTL -> explicit RemoteTimeout.
        faults.set_delay_ms(120);
        assert!(matches!(
            run_same_agent_workflow(&proxy_chan, sup_a, cap_local, 40),
            Err(AosError::RemoteTimeout { peer_cell: 2, .. })
        ));
        faults.set_delay_ms(0);

        // 5. Remote capability revocation -> immediate CapRevoked.
        cell_b.cap_revoke(cap_remote, true).unwrap();
        assert!(matches!(
            run_same_agent_workflow(&proxy_chan, sup_a, cap_local, 1000),
            Err(AosError::CapRevoked(_))
        ));
    }
}
