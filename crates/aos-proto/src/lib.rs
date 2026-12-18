//! `aos-proto`: Zero-dependency core primitives, exact 96-byte wire header,
//! FIPS 180-4 SHA-256, RFC 4231 HMAC-SHA256, and Merkle root verification.

use std::fmt;

pub const AOS_MAGIC: u32 = 0x414F_5331; // "AOS1"
pub const AOS_VERSION: u16 = 1;
pub const MAX_DELEGATION_DEPTH: u8 = 4;
pub const MAX_PAYLOAD_BYTES: usize = 64 * 1024 * 1024;

pub type AgentId = u64;
pub type CellId = u64;
pub type CapId = u64;
pub type AuditSeq = u64;

/// Frame flags (bitmask).
pub mod flags {
    pub const URGENT: u16 = 1 << 0;
    pub const ZERO_COPY_REF: u16 = 1 << 1;
    pub const TAINT_UNTRUSTED: u16 = 1 << 2;
    pub const LABEL_SECRET: u16 = 1 << 3;
    pub const REMOTE_PROXY: u16 = 1 << 4;
}

/// Information-flow taint & confidentiality labels (64-bit mask).
pub mod taint {
    pub const CLEAN: u64 = 0;
    pub const UNTRUSTED_INPUT: u64 = 1 << 0;
    pub const SECRET_DATA: u64 = 1 << 1;
    pub const PII_DATA: u64 = 1 << 2;
    pub const EPHEMERAL_CODE: u64 = 1 << 3;
    pub const EXTERNAL_WEB: u64 = 1 << 4;

    pub fn describe(mask: u64) -> String {
        if mask == 0 {
            return "CLEAN".to_string();
        }
        let mut parts = Vec::new();
        if mask & UNTRUSTED_INPUT != 0 {
            parts.push("UNTRUSTED_INPUT");
        }
        if mask & SECRET_DATA != 0 {
            parts.push("SECRET_DATA");
        }
        if mask & PII_DATA != 0 {
            parts.push("PII_DATA");
        }
        if mask & EPHEMERAL_CODE != 0 {
            parts.push("EPHEMERAL_CODE");
        }
        if mask & EXTERNAL_WEB != 0 {
            parts.push("EXTERNAL_WEB");
        }
        parts.join("|")
    }
}

/// Capability permission bitmask.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Rights(pub u32);

impl Rights {
    pub const NONE: Self = Self(0);
    pub const READ: Self = Self(1 << 0);
    pub const WRITE: Self = Self(1 << 1);
    pub const EXEC: Self = Self(1 << 2);
    pub const SEND: Self = Self(1 << 3);
    pub const RECV: Self = Self(1 << 4);
    pub const DELEGATE: Self = Self(1 << 5);
    pub const EGRESS: Self = Self(1 << 6);
    pub const DECLASSIFY: Self = Self(1 << 7);
    pub const ALL: Self = Self(0xFF);

    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    pub const fn contains(self, req: Self) -> bool {
        (self.0 & req.0) == req.0
    }

    pub const fn is_subset_of(self, parent: Self) -> bool {
        (self.0 & !parent.0) == 0
    }
}

/// Resource attenuation scope attached to every capability.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Scope {
    /// Any resource (root supervisor only).
    Any,
    /// Restricted to a filesystem prefix (canonicalized, no `..` traversal).
    FsPrefix(String),
    /// Restricted to an exact or wildcard-subdomain network host (e.g. "api.internal.local").
    NetHost(String),
    /// Restricted to a specific email/message recipient domain (e.g. "@company.internal").
    RecipientDomain(String),
    /// Restricted to a named local tool or service.
    Tool(String),
    /// Restricted to a specific peer Cell / Agent.
    PeerCell(CellId),
}

impl Scope {
    /// Checks whether `child` is strictly narrower than or equal to `self`.
    pub fn allows_attenuation(&self, child: &Scope) -> bool {
        match (self, child) {
            (Scope::Any, _) => true,
            (Scope::FsPrefix(p), Scope::FsPrefix(c)) => {
                !c.contains("..") && c.starts_with(p.as_str())
            }
            (Scope::NetHost(p), Scope::NetHost(c)) => {
                if let Some(suffix) = p.strip_prefix("*.") {
                    c == suffix || c.ends_with(&format!(".{}", suffix))
                } else {
                    p == c
                }
            }
            (Scope::RecipientDomain(p), Scope::RecipientDomain(c)) => p == c,
            (Scope::Tool(p), Scope::Tool(c)) => p == c,
            (Scope::PeerCell(p), Scope::PeerCell(c)) => p == c,
            _ => false,
        }
    }

    /// Checks whether an actual target string satisfies this scope.
    pub fn permits_target(&self, target: &str) -> bool {
        match self {
            Scope::Any => true,
            Scope::FsPrefix(prefix) => {
                !target.contains("..") && target.starts_with(prefix.as_str())
            }
            Scope::NetHost(allowed) => {
                if let Some(suffix) = allowed.strip_prefix("*.") {
                    target == suffix || target.ends_with(&format!(".{}", suffix))
                } else {
                    target == allowed
                }
            }
            Scope::RecipientDomain(domain) => target.ends_with(domain.as_str()),
            Scope::Tool(name) => target == name,
            Scope::PeerCell(cid) => target == cid.to_string(),
        }
    }
}

/// First-class boundary, security, and distributed failure outcomes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AosError {
    CapNotFound(CapId),
    CapRevoked(CapId),
    CapExpired(CapId),
    InsufficientRights { required: Rights, held: Rights },
    ScopeViolation { scope: String, target: String },
    DelegationDepthExceeded { max_depth: u8 },
    BudgetExhausted(CapId),
    TaintPolicyBlocked { taint: u64, sink: String, reason: String },
    SandboxViolation(String),
    SandboxTimeout { limit_ms: u64 },
    RemoteTimeout { peer_cell: CellId, ttl_ms: u32 },
    RemoteUnreachable { peer_cell: CellId, detail: String },
    Degraded(String),
    InvalidFrame(String),
    AuditTampered { seq: AuditSeq, detail: String },
    Io(String),
}

impl fmt::Display for AosError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}", self)
    }
}

impl std::error::Error for AosError {}

/// Exact 96-byte fixed wire header (RFC 0001).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameHeader {
    pub magic: u32,          // 0..4
    pub version: u16,        // 4..6
    pub flags: u16,          // 6..8
    pub msg_id: u64,         // 8..16
    pub causal_parent: u64,  // 16..24
    pub src_agent: AgentId,  // 24..32
    pub dst_agent: AgentId,  // 32..40
    pub cap_id: CapId,       // 40..48
    pub audit_seq: AuditSeq, // 48..56
    pub ttl_ms: u32,         // 56..60
    pub payload_len: u32,    // 60..64
    pub payload_off: u64,    // 64..72
    pub taint_mask: u64,     // 72..80
    pub mac_tag: [u8; 16],   // 80..96
}

// Compile-time guarantee: RFC 0001 exact byte count.
const _: () = assert!(std::mem::size_of::<FrameHeader>() == 96);

impl FrameHeader {
    pub const SIZE: usize = 96;

    pub fn new(
        msg_id: u64,
        causal_parent: u64,
        src_agent: AgentId,
        dst_agent: AgentId,
        cap_id: CapId,
        payload_len: u32,
    ) -> Self {
        Self {
            magic: AOS_MAGIC,
            version: AOS_VERSION,
            flags: 0,
            msg_id,
            causal_parent,
            src_agent,
            dst_agent,
            cap_id,
            audit_seq: 0,
            ttl_ms: 5_000,
            payload_len,
            payload_off: 0,
            taint_mask: taint::CLEAN,
            mac_tag: [0u8; 16],
        }
    }

    /// Canonical little-endian serialization (96 bytes).
    pub fn to_bytes(&self) -> [u8; 96] {
        let mut buf = [0u8; 96];
        buf[0..4].copy_from_slice(&self.magic.to_le_bytes());
        buf[4..6].copy_from_slice(&self.version.to_le_bytes());
        buf[6..8].copy_from_slice(&self.flags.to_le_bytes());
        buf[8..16].copy_from_slice(&self.msg_id.to_le_bytes());
        buf[16..24].copy_from_slice(&self.causal_parent.to_le_bytes());
        buf[24..32].copy_from_slice(&self.src_agent.to_le_bytes());
        buf[32..40].copy_from_slice(&self.dst_agent.to_le_bytes());
        buf[40..48].copy_from_slice(&self.cap_id.to_le_bytes());
        buf[48..56].copy_from_slice(&self.audit_seq.to_le_bytes());
        buf[56..60].copy_from_slice(&self.ttl_ms.to_le_bytes());
        buf[60..64].copy_from_slice(&self.payload_len.to_le_bytes());
        buf[64..72].copy_from_slice(&self.payload_off.to_le_bytes());
        buf[72..80].copy_from_slice(&self.taint_mask.to_le_bytes());
        buf[80..96].copy_from_slice(&self.mac_tag);
        buf
    }

    pub fn from_bytes(buf: &[u8; 96]) -> Result<Self, AosError> {
        let magic = u32::from_le_bytes(buf[0..4].try_into().unwrap());
        let version = u16::from_le_bytes(buf[4..6].try_into().unwrap());
        if magic != AOS_MAGIC {
            return Err(AosError::InvalidFrame(format!("bad magic: 0x{:08x}", magic)));
        }
        if version != AOS_VERSION {
            return Err(AosError::InvalidFrame(format!("unsupported version: {}", version)));
        }
        let payload_len = u32::from_le_bytes(buf[60..64].try_into().unwrap());
        if payload_len as usize > MAX_PAYLOAD_BYTES {
            return Err(AosError::InvalidFrame(format!("payload too large: {}", payload_len)));
        }
        let mut mac_tag = [0u8; 16];
        mac_tag.copy_from_slice(&buf[80..96]);
        Ok(Self {
            magic,
            version,
            flags: u16::from_le_bytes(buf[6..8].try_into().unwrap()),
            msg_id: u64::from_le_bytes(buf[8..16].try_into().unwrap()),
            causal_parent: u64::from_le_bytes(buf[16..24].try_into().unwrap()),
            src_agent: u64::from_le_bytes(buf[24..32].try_into().unwrap()),
            dst_agent: u64::from_le_bytes(buf[32..40].try_into().unwrap()),
            cap_id: u64::from_le_bytes(buf[40..48].try_into().unwrap()),
            audit_seq: u64::from_le_bytes(buf[48..56].try_into().unwrap()),
            ttl_ms: u32::from_le_bytes(buf[56..60].try_into().unwrap()),
            payload_len,
            payload_off: u64::from_le_bytes(buf[64..72].try_into().unwrap()),
            taint_mask: u64::from_le_bytes(buf[72..80].try_into().unwrap()),
            mac_tag,
        })
    }

    /// Computes truncated 128-bit HMAC-SHA256 over the first 80 header bytes + payload.
    pub fn compute_mac(&self, key: &[u8], payload: &[u8]) -> [u8; 16] {
        let bytes = self.to_bytes();
        let mut msg = Vec::with_capacity(80 + payload.len());
        msg.extend_from_slice(&bytes[0..80]);
        msg.extend_from_slice(payload);
        let full = crypto::hmac_sha256(key, &msg);
        let mut tag = [0u8; 16];
        tag.copy_from_slice(&full[0..16]);
        tag
    }

    pub fn sign(&mut self, key: &[u8], payload: &[u8]) {
        self.mac_tag = self.compute_mac(key, payload);
    }

    pub fn verify_mac(&self, key: &[u8], payload: &[u8]) -> bool {
        let expected = self.compute_mac(key, payload);
        crypto::ct_eq(&self.mac_tag, &expected)
    }
}

/// Pure-Rust FIPS 180-4 SHA-256, RFC 4231 HMAC-SHA256, and Merkle root utilities.
pub mod crypto {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];

    pub fn sha256(data: &[u8]) -> [u8; 32] {
        let mut h: [u32; 8] = [
            0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
            0x5be0cd19,
        ];

        let bit_len = (data.len() as u64) * 8;
        let rem = data.len() % 64;
        let pad_len = if rem < 56 { 56 - rem } else { 120 - rem };
        let total = data.len() + pad_len + 8;

        let mut padded = Vec::with_capacity(total);
        padded.extend_from_slice(data);
        padded.push(0x80);
        padded.resize(data.len() + pad_len, 0);
        padded.extend_from_slice(&bit_len.to_be_bytes());

        let mut w = [0u32; 64];
        for chunk in padded.chunks_exact(64) {
            for i in 0..16 {
                w[i] = u32::from_be_bytes([
                    chunk[4 * i],
                    chunk[4 * i + 1],
                    chunk[4 * i + 2],
                    chunk[4 * i + 3],
                ]);
            }
            for i in 16..64 {
                let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
                let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
                w[i] = w[i - 16]
                    .wrapping_add(s0)
                    .wrapping_add(w[i - 7])
                    .wrapping_add(s1);
            }

            let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
            for i in 0..64 {
                let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
                let ch = (e & f) ^ ((!e) & g);
                let temp1 = hh
                    .wrapping_add(s1)
                    .wrapping_add(ch)
                    .wrapping_add(K[i])
                    .wrapping_add(w[i]);
                let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
                let maj = (a & b) ^ (a & c) ^ (b & c);
                let temp2 = s0.wrapping_add(maj);

                hh = g;
                g = f;
                f = e;
                e = d.wrapping_add(temp1);
                d = c;
                c = b;
                b = a;
                a = temp1.wrapping_add(temp2);
            }

            h[0] = h[0].wrapping_add(a);
            h[1] = h[1].wrapping_add(b);
            h[2] = h[2].wrapping_add(c);
            h[3] = h[3].wrapping_add(d);
            h[4] = h[4].wrapping_add(e);
            h[5] = h[5].wrapping_add(f);
            h[6] = h[6].wrapping_add(g);
            h[7] = h[7].wrapping_add(hh);
        }

        let mut out = [0u8; 32];
        for (i, word) in h.iter().enumerate() {
            out[4 * i..4 * i + 4].copy_from_slice(&word.to_be_bytes());
        }
        out
    }

    pub fn hmac_sha256(key: &[u8], msg: &[u8]) -> [u8; 32] {
        let mut block = [0u8; 64];
        if key.len() > 64 {
            let hashed = sha256(key);
            block[..32].copy_from_slice(&hashed);
        } else {
            block[..key.len()].copy_from_slice(key);
        }

        let mut ipad = [0x36u8; 64];
        let mut opad = [0x5cu8; 64];
        for i in 0..64 {
            ipad[i] ^= block[i];
            opad[i] ^= block[i];
        }

        let mut inner = Vec::with_capacity(64 + msg.len());
        inner.extend_from_slice(&ipad);
        inner.extend_from_slice(msg);
        let inner_hash = sha256(&inner);

        let mut outer = [0u8; 96];
        outer[..64].copy_from_slice(&opad);
        outer[64..96].copy_from_slice(&inner_hash);
        sha256(&outer)
    }

    /// Constant-time equality comparison.
    pub fn ct_eq(a: &[u8], b: &[u8]) -> bool {
        if a.len() != b.len() {
            return false;
        }
        let mut diff = 0u8;
        for i in 0..a.len() {
            diff |= a[i] ^ b[i];
        }
        diff == 0
    }

    pub fn hex_encode(bytes: &[u8]) -> String {
        const HEX: &[u8; 16] = b"0123456789abcdef";
        let mut s = String::with_capacity(bytes.len() * 2);
        for &b in bytes {
            s.push(HEX[(b >> 4) as usize] as char);
            s.push(HEX[(b & 0x0f) as usize] as char);
        }
        s
    }

    /// Computes a binary Merkle root over 32-byte leaves.
    pub fn merkle_root(leaves: &[[u8; 32]]) -> [u8; 32] {
        if leaves.is_empty() {
            return [0u8; 32];
        }
        let mut level: Vec<[u8; 32]> = leaves.to_vec();
        while level.len() > 1 {
            let mut next = Vec::with_capacity((level.len() + 1) / 2);
            let mut i = 0;
            while i < level.len() {
                let left = level[i];
                let right = if i + 1 < level.len() {
                    level[i + 1]
                } else {
                    left
                };
                let mut combined = [0u8; 65];
                combined[0] = 0x01; // domain separator for internal nodes
                combined[1..33].copy_from_slice(&left);
                combined[33..65].copy_from_slice(&right);
                next.push(sha256(&combined));
                i += 2;
            }
            level = next;
        }
        level[0]
    }
}

/// Minimal JSON string escaping utility for zero-dependency structured output.
pub fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nist_sha256_vectors() {
        assert_eq!(
            crypto::hex_encode(&crypto::sha256(b"")),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            crypto::hex_encode(&crypto::sha256(b"abc")),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            crypto::hex_encode(&crypto::sha256(
                b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"
            )),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
    }

    #[test]
    fn rfc4231_hmac_sha256_vector() {
        // Test Case 2: key = "Jefe", data = "what do ya want for nothing?"
        let mac = crypto::hmac_sha256(b"Jefe", b"what do ya want for nothing?");
        assert_eq!(
            crypto::hex_encode(&mac),
            "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
        );
    }

    #[test]
    fn frame_header_roundtrip_and_mac() {
        let mut hdr = FrameHeader::new(42, 41, 1, 2, 99, 5);
        hdr.flags = flags::ZERO_COPY_REF | flags::TAINT_UNTRUSTED;
        hdr.taint_mask = taint::UNTRUSTED_INPUT;
        hdr.sign(b"cell-secret-key", b"hello");

        let raw = hdr.to_bytes();
        assert_eq!(raw.len(), 96);
        let parsed = FrameHeader::from_bytes(&raw).unwrap();
        assert_eq!(parsed, hdr);
        assert!(parsed.verify_mac(b"cell-secret-key", b"hello"));
        assert!(!parsed.verify_mac(b"cell-secret-key", b"tampered"));
    }

    #[test]
    fn scope_attenuation_rules() {
        let root = Scope::FsPrefix("/workspace/".into());
        assert!(root.allows_attenuation(&Scope::FsPrefix("/workspace/public/".into())));
        assert!(!root.allows_attenuation(&Scope::FsPrefix("/etc/".into())));
        assert!(!root.allows_attenuation(&Scope::FsPrefix("/workspace/../etc/".into())));

        let net = Scope::NetHost("*.internal.local".into());
        assert!(net.allows_attenuation(&Scope::NetHost("api.internal.local".into())));
        assert!(!net.allows_attenuation(&Scope::NetHost("evil.com".into())));
    }
}
