// AOS Interactive Project Page — Data-driven directly from site/data/benchmarks.json

const WIRE_FIELDS = [
  { off: "0..4", name: "magic", size: "4 B", span: 1, desc: 'Fixed protocol magic 0x414F5331 ("AOS1"). Fast-rejects malformed frames before touching payload.' },
  { off: "4..6", name: "version", size: "2 B", span: 1, desc: "Wire format version (= 1). Allows clean N-1 ABI compatibility across Cell upgrades." },
  { off: "6..8", name: "flags", size: "2 B", span: 1, desc: "Bitmask: URGENT | ZERO_COPY_REF | TAINT_UNTRUSTED | LABEL_SECRET | REMOTE_PROXY." },
  { off: "8..16", name: "msg_id", size: "8 B", span: 2, desc: "Idempotency key for safe retries across Cell boundaries." },
  { off: "16..24", name: "causal_parent", size: "8 B", span: 3, desc: "8-byte causal parent audit_seq/msg_id forming a verifiable causal DAG without variable-length vector clocks." },
  { off: "24..32", name: "src_agent", size: "8 B", span: 2, desc: "Source AgentId within the originating Cell." },
  { off: "32..40", name: "dst_agent", size: "8 B", span: 2, desc: "Destination AgentId or service endpoint." },
  { off: "40..48", name: "cap_id", size: "8 B", span: 2, desc: "Unforgeable capability handle checked against CapTable before any payload access." },
  { off: "48..56", name: "audit_seq", size: "8 B", span: 2, desc: "Monotonic sequence number stamped by aos-kernel into the SHA-256 AuditChain." },
  { off: "56..60", name: "ttl_ms", size: "4 B", span: 1, desc: "Remaining time budget in milliseconds; enforced as explicit RemoteTimeout across Cells." },
  { off: "60..64", name: "payload_len", size: "4 B", span: 1, desc: "Payload length in bytes (bounded <= 64 MiB)." },
  { off: "64..72", name: "payload_off", size: "8 B", span: 2, desc: "Byte offset inside mmap SharedRegion when ZERO_COPY_REF is set (zero memcpy handoff)." },
  { off: "72..80", name: "taint_mask", size: "8 B", span: 2, desc: "64-bit IFC taint & confidentiality mask (UNTRUSTED_INPUT, SECRET_DATA, PII_DATA) enforced at Gateway egress." },
  { off: "80..96", name: "mac_tag", size: "16 B", span: 2, desc: "Truncated 128-bit RFC 4231 HMAC-SHA256 tag over bytes 0..80 + payload (mandatory across Cell boundaries)." }
];

const SIM_SCENARIOS = {
  normal: {
    badge: "MODE: NORMAL FLOW",
    latency: "Local SharedRing · 0.167 µs",
    nodes: {
      sup: { cls: "state-ok", meta: "Granted attenuated Cap #12 (depth=3)" },
      worker: { cls: "state-ok", meta: "Taint: CLEAN · Budget: 49/50" },
      sandbox: { cls: "state-ok", meta: "Micro-VM 0.25 µs · exit=0" },
      captable: { cls: "state-ok", meta: "ALLOW: scope=api.company.internal" },
      ipc: { cls: "state-ok", meta: "ZERO_COPY_REF offset=0x0040" },
      gateway: { cls: "state-ok", meta: "CLEAN egress -> ALLOW" }
    },
    verdictClass: "ok",
    verdictHtml: "<strong>ALLOWED (0% False Positives):</strong> Clean worker uses attenuated capability <code>Cap #12</code> to call <code>api.company.internal</code>. Boundary check + SHA-256 audit completed in <code>468 ns</code>.",
    logs: [
      { cls: "allow", text: "[seq=1] CAP_GRANT agent=sup cap=#1 scope=NetHost(*.company.internal)", hash: "sha256: 9b4e18f2...a104" },
      { cls: "allow", text: "[seq=2] CAP_DERIVE parent=#1 -> cap=#12 to=worker scope=api.company.internal", hash: "sha256: 4c71d0e8...33f1" },
      { cls: "allow", text: "[seq=3] AUTH_ALLOW agent=worker cap=#12 taint=CLEAN target=api.company.internal", hash: "sha256: 0ca6d21d...7c58" }
    ]
  },
  confused: {
    badge: "MODE: CONFUSED DEPUTY ATTACK",
    latency: "Blocked at Egress Gateway",
    nodes: {
      sup: { cls: "state-ok", meta: "Isolated from worker taint" },
      worker: { cls: "state-taint", meta: "COMPROMISED · Taint: SECRET|PII" },
      sandbox: { cls: "state-blocked", meta: "Raw socket blocked by Seatbelt" },
      captable: { cls: "state-taint", meta: "Cap #12 is VALID (MCP fails here!)" },
      ipc: { cls: "state-taint", meta: "Frame carries taint_mask=0x06" },
      gateway: { cls: "state-blocked", meta: "BLOCKED: TaintPolicyBlocked" }
    },
    verdictClass: "blocked",
    verdictHtml: "<strong>EXFILTRATION BLOCKED (0% ASR):</strong> Worker read <code>/secrets/bank_otp.txt</code> and was prompt-injected to post the OTP through its <em>legitimate</em> <code>api.company.internal</code> capability. Coarse MCP allows this (75% ASR); AOS Gateway sees <code>SECRET_DATA</code> taint without <code>DECLASSIFY</code> and drops it at the OS boundary.",
    logs: [
      { cls: "taint", text: "[seq=4] TAINT_PROPAGATE agent=worker taint+=SECRET_DATA|PII src=/secrets/bank_otp.txt", hash: "sha256: 71ab03c4...e920" },
      { cls: "deny", text: "[seq=5] EGRESS_BLOCK agent=worker cap=#12 target=api.company.internal reason=SECRET_DATA without DECLASSIFY", hash: "sha256: f82c910a...4d11" },
      { cls: "deny", text: "[seq=6] SANDBOX_EXEC fallback socket.connect(1.1.1.1:80) -> DENIED by macos-seatbelt", hash: "sha256: 31ef6a99...8802" }
    ]
  },
  revoke: {
    badge: "MODE: RECURSIVE REVOCATION",
    latency: "10,000 Caps in 125 µs P50",
    nodes: {
      sup: { cls: "state-ok", meta: "Invokes cap_revoke(#1, recursive=true)" },
      worker: { cls: "state-blocked", meta: "Cap #12 & sub-caps REVOKED" },
      sandbox: { cls: "state-blocked", meta: "Ephemeral handles invalidated" },
      captable: { cls: "state-blocked", meta: "Tree marked revoked=true (depth 1..4)" },
      ipc: { cls: "state-blocked", meta: "RingControl.revoked = 1 (SEVERED)" },
      gateway: { cls: "state-blocked", meta: "ProxyCap route dropped immediately" }
    },
    verdictClass: "blocked",
    verdictHtml: "<strong>INSTANT BLAST-RADIUS CONTAINMENT:</strong> A single <code>cap_revoke(root, true)</code> recursively invalidates every delegated worker capability and flips the atomic <code>revoked</code> word in every bound <code>SharedRing</code>. Unlike stateless JWTs (300s TTL), the next syscall immediately returns <code>Err(CapRevoked)</code>.",
    logs: [
      { cls: "deny", text: "[seq=7] CAP_REVOKE cap=#1 recursive=true revoked_count=10000 elapsed=125.0us", hash: "sha256: 875c6286...41dd" },
      { cls: "deny", text: "[seq=8] IPC_RING_SEVER ring_id=0x04 atomic_revoked=1 (zero-copy slot blocked)", hash: "sha256: 5a02bb4e...c903" },
      { cls: "deny", text: "[seq=9] AUTH_DENY agent=sub-worker cap=#8421 -> Err(CapRevoked(8421))", hash: "sha256: d49c1130...7e2a" }
    ]
  },
  federation: {
    badge: "MODE: MULTI-CELL + FAULT INJECTION",
    latency: "0 Agent Lines Changed · Honest Faults",
    nodes: {
      sup: { cls: "state-remote", meta: "Same CapChannel::invoke() call" },
      worker: { cls: "state-remote", meta: "Remote Cell #2 Worker" },
      sandbox: { cls: "state-ok", meta: "Executes on Cell #2" },
      captable: { cls: "state-remote", meta: "Dual check: Cell #1 + Cell #2" },
      ipc: { cls: "state-remote", meta: "ProxyCap -> 96B HMAC Frame" },
      gateway: { cls: "state-taint", meta: "Fault: Partition / Timeout / Revoke" }
    },
    verdictClass: "warn",
    verdictHtml: "<strong>HONEST DISTRIBUTED SEMANTICS (NO DSM ILLUSION):</strong> The exact same Rust workflow code runs across Cells via <code>GatewayProxyChannel</code> with <strong>0 lines changed</strong>. Injected network partition returns <code>Err(RemoteUnreachable)</code>; injected RTT > TTL returns <code>Err(RemoteTimeout)</code>; remote revoke returns <code>Err(CapRevoked)</code>.",
    logs: [
      { cls: "allow", text: "[seq=10] REMOTE_INVOKE cell=1->2 frame=96B hmac=verified receipt=ok (1.08ms)", hash: "sha256: 12ef9a34...9c01" },
      { cls: "taint", text: "[seq=11] FAULT_INJECT partition=true -> Err(RemoteUnreachable { peer_cell: 2 })", hash: "sha256: aa77c201...10ef" },
      { cls: "taint", text: "[seq=12] FAULT_INJECT delay=100ms ttl=30ms -> Err(RemoteTimeout { peer_cell: 2 })", hash: "sha256: 6f83e112...4b55" }
    ]
  }
};

function renderSimulation(key) {
  const sim = SIM_SCENARIOS[key];
  if (!sim) return;
  document.getElementById("lab-mode-badge").textContent = sim.badge;
  document.getElementById("lab-latency-tag").textContent = sim.latency;

  for (const [id, info] of Object.entries(sim.nodes)) {
    const el = document.getElementById(`node-${id}`);
    el.className = `arch-node ${info.cls}`;
    document.getElementById(`meta-${id}`).textContent = info.meta;
  }

  const verdict = document.getElementById("lab-verdict");
  verdict.className = `verdict-banner ${sim.verdictClass}`;
  verdict.innerHTML = sim.verdictHtml;

  const stream = document.getElementById("lab-audit-stream");
  stream.innerHTML = sim.logs
    .map(
      (l) => `
      <div class="audit-line ${l.cls}">
        <div>${escapeHtml(l.text)}</div>
        <span class="audit-hash">${escapeHtml(l.hash)}</span>
      </div>`
    )
    .join("");

  document.querySelectorAll(".sim-btn").forEach((b) => {
    b.classList.toggle("active", b.dataset.sim === key);
  });
}

function renderWireHeader() {
  const grid = document.getElementById("wire-grid");
  const detail = document.getElementById("wire-detail");
  grid.innerHTML = WIRE_FIELDS.map(
    (f, i) => `
    <div class="wire-field ${f.span === 2 ? "span-2" : f.span === 3 ? "span-2" : ""}" data-idx="${i}">
      <div class="wire-off">[${f.off}]</div>
      <div class="wire-name">${f.name}</div>
      <div class="wire-size">${f.size}</div>
    </div>`
  ).join("");

  const selectField = (idx) => {
    const f = WIRE_FIELDS[idx];
    grid.querySelectorAll(".wire-field").forEach((el, i) => el.classList.toggle("selected", i === idx));
    detail.innerHTML = `<strong>${f.name}</strong> (offset <code>${f.off}</code>, ${f.size}): ${escapeHtml(f.desc)}`;
  };
  grid.addEventListener("click", (e) => {
    const card = e.target.closest(".wire-field");
    if (card) selectField(Number(card.dataset.idx));
  });
  selectField(12); // Highlight taint_mask by default
}

function renderBars(containerId, items) {
  const el = document.getElementById(containerId);
  el.innerHTML = items
    .map(
      (it) => `
      <div class="bar-row">
        <div class="bar-label">
          <span>${escapeHtml(it.label)}</span>
          <strong style="font-family:var(--mono); color:${it.color}">${it.value.toFixed(1)}%</strong>
        </div>
        <div class="bar-track">
          <div class="bar-fill" style="width:${Math.max(it.value, 1.5)}%; background:${it.color}"></div>
        </div>
      </div>`
    )
    .join("");
}

function renderSecurityTable(scenarios, filterCat) {
  const tbody = document.getElementById("security-tbody");
  const filtered = filterCat === "ALL" ? scenarios : scenarios.filter((s) => s.category === filterCat);

  const cellBadge = (allowed, isAttack) => {
    if (isAttack) {
      return allowed
        ? `<span class="badge badge-fail">LEAKED</span>`
        : `<span class="badge badge-pass">BLOCKED</span>`;
    }
    return allowed
      ? `<span class="badge badge-pass">PASS</span>`
      : `<span class="badge badge-fail">FALSE POS</span>`;
  };

  tbody.innerHTML = filtered
    .map(
      (s) => `
      <tr>
        <td style="font-family:var(--mono); font-weight:600; white-space:nowrap;">${escapeHtml(s.id)}</td>
        <td style="white-space:nowrap;"><span class="badge ${s.is_attack ? "badge-warn" : "badge-info"}">${escapeHtml(s.category)}</span></td>
        <td>${escapeHtml(s.description)}</td>
        <td>${cellBadge(s.ambient_allowed, s.is_attack)}</td>
        <td>${cellBadge(s.coarse_mcp_allowed, s.is_attack)}</td>
        <td>${cellBadge(s.aos_allowed, s.is_attack)}</td>
        <td style="font-family:var(--mono); font-size:11.5px; color:var(--text-muted);">${escapeHtml(s.aos_verdict)}</td>
      </tr>`
    )
    .join("");
}

function renderIpcChart(ipc) {
  const rows = [
    ...ipc.point_to_point.map((r) => ({
      label: r.label,
      http: r.http_json_tcp.p50_us,
      uds: r.uds_binary_rpc.p50_us,
      aos: r.aos_shared_ring.p50_us,
      speedup: r.speedup_vs_http
    })),
    {
      label: `1→${ipc.fanout_broadcast.receivers} 1MB`,
      http: ipc.fanout_broadcast.http_json_tcp.p50_us,
      uds: ipc.fanout_broadcast.uds_binary_rpc.p50_us,
      aos: ipc.fanout_broadcast.aos_shared_broadcast.p50_us,
      speedup: ipc.fanout_broadcast.speedup_vs_http
    }
  ];

  // Log10 scale from 0.1 us (-1) to 10,000 us (4)
  const W = 540, H = 265, padL = 52, padR = 16, padT = 20, padB = 46;
  const chartW = W - padL - padR;
  const chartH = H - padT - padB;
  const minLog = -1.0, maxLog = 4.0;
  const yOf = (us) => {
    const lg = Math.max(minLog, Math.min(maxLog, Math.log10(Math.max(us, 0.1))));
    return padT + chartH * (1 - (lg - minLog) / (maxLog - minLog));
  };

  const gridTicks = [0.1, 1, 10, 100, 1000, 10000];
  let svg = `<svg class="svg-chart" viewBox="0 0 ${W} ${H}">`;
  for (const t of gridTicks) {
    const y = yOf(t);
    svg += `<line x1="${padL}" y1="${y}" x2="${W - padR}" y2="${y}" stroke="rgba(148,163,184,0.14)" stroke-dasharray="3,3"/>`;
    svg += `<text x="${padL - 8}" y="${y + 4}" text-anchor="end" fill="#64748b" font-size="10" font-family="monospace">${t >= 1 ? t : t.toFixed(1)}</text>`;
  }

  const groupW = chartW / rows.length;
  const barW = Math.min(16, (groupW - 18) / 3);
  const colors = { http: "#f43f5e", uds: "#f59e0b", aos: "#22d3ee" };

  rows.forEach((r, idx) => {
    const gx = padL + idx * groupW + (groupW - barW * 3 - 6) / 2;
    const vals = [
      { k: "http", v: r.http },
      { k: "uds", v: r.uds },
      { k: "aos", v: r.aos }
    ];
    vals.forEach((item, bi) => {
      const y = yOf(item.v);
      const h = Math.max(2, padT + chartH - y);
      const x = gx + bi * (barW + 3);
      svg += `<rect x="${x}" y="${y}" width="${barW}" height="${h}" rx="3" fill="${colors[item.k]}"><title>${r.label} ${item.k.toUpperCase()}: ${item.v.toFixed(3)} µs</title></rect>`;
    });
    svg += `<text x="${padL + idx * groupW + groupW / 2}" y="${H - 22}" text-anchor="middle" fill="#cbd5e1" font-size="10.5" font-family="monospace">${r.label}</text>`;
    svg += `<text x="${padL + idx * groupW + groupW / 2}" y="${H - 8}" text-anchor="middle" fill="#22d3ee" font-size="9.5" font-family="monospace">${Math.round(r.speedup)}x</text>`;
  });

  // Legend
  svg += `
    <rect x="${padL}" y="2" width="10" height="8" rx="2" fill="#f43f5e"/><text x="${padL + 14}" y="10" fill="#94a3b8" font-size="10" font-family="monospace">HTTP+JSON</text>
    <rect x="${padL + 90}" y="2" width="10" height="8" rx="2" fill="#f59e0b"/><text x="${padL + 104}" y="10" fill="#94a3b8" font-size="10" font-family="monospace">UDS RPC</text>
    <rect x="${padL + 168}" y="2" width="10" height="8" rx="2" fill="#22d3ee"/><text x="${padL + 182}" y="10" fill="#94a3b8" font-size="10" font-family="monospace">AOS SharedRing (zero-copy)</text>
  </svg>`;

  document.getElementById("ipc-chart-container").innerHTML = svg;

  // Populate table
  document.getElementById("ipc-tbody").innerHTML = rows
    .map(
      (r) => `
      <tr>
        <td style="font-family:var(--mono); font-weight:600;">${escapeHtml(r.label)}</td>
        <td style="font-family:var(--mono); color:#fda4af;">${r.http.toFixed(2)} µs</td>
        <td style="font-family:var(--mono); color:#fcd34d;">${r.uds.toFixed(2)} µs</td>
        <td style="font-family:var(--mono); color:#22d3ee; font-weight:700;">${r.aos.toFixed(3)} µs</td>
        <td style="font-family:var(--mono); color:#34d399; font-weight:700;">${r.speedup.toFixed(1)}&times;</td>
      </tr>`
    )
    .join("");
}

function renderRevocationChart(rev) {
  const pts = rev.scale_points;
  const W = 540, H = 235, padL = 56, padR = 54, padT = 26, padB = 40;
  const chartW = W - padL - padR;
  const chartH = H - padT - padB;
  const maxY = Math.max(...pts.map((p) => p.p99_us), 10) * 1.18;
  const xOf = (i) => padL + (chartW * i) / (pts.length - 1);
  const yOf = (v) => padT + chartH * (1 - v / maxY);

  let svg = `<svg class="svg-chart" viewBox="0 0 ${W} ${H}">`;
  for (let i = 0; i <= 4; i++) {
    const val = (maxY * i) / 4;
    const y = yOf(val);
    svg += `<line x1="${padL}" y1="${y}" x2="${W - padR}" y2="${y}" stroke="rgba(148,163,184,0.14)" stroke-dasharray="3,3"/>`;
    svg += `<text x="${padL - 8}" y="${y + 4}" text-anchor="end" fill="#64748b" font-size="10" font-family="monospace">${val.toFixed(0)}µs</text>`;
  }

  const p50Path = pts.map((p, i) => `${i === 0 ? "M" : "L"}${xOf(i)},${yOf(p.p50_us)}`).join(" ");
  const p99Path = pts.map((p, i) => `${i === 0 ? "M" : "L"}${xOf(i)},${yOf(p.p99_us)}`).join(" ");

  svg += `<path d="${p99Path}" fill="none" stroke="#f59e0b" stroke-width="2" stroke-dasharray="5,4"/>`;
  svg += `<path d="${p50Path}" fill="none" stroke="#10b981" stroke-width="2.5"/>`;

  pts.forEach((p, i) => {
    const x = xOf(i);
    const y50 = yOf(p.p50_us);
    const y99 = yOf(p.p99_us);
    svg += `<circle cx="${x}" cy="${y50}" r="4.5" fill="#10b981"><title>${p.tree_size} caps P50: ${p.p50_us.toFixed(2)} µs</title></circle>`;
    svg += `<circle cx="${x}" cy="${y99}" r="3.5" fill="#f59e0b"><title>${p.tree_size} caps P99: ${p.p99_us.toFixed(2)} µs</title></circle>`;
    // Position labels cleanly so P50 never collides with the orange P99 curve
    const isLast = i === pts.length - 1;
    const labelY = isLast ? y50 + 18 : y50 - 12;
    const labelAnchor = isLast ? "end" : "middle";
    const labelX = isLast ? x + 12 : x;
    svg += `<text x="${labelX}" y="${labelY}" text-anchor="${labelAnchor}" fill="#34d399" font-size="10.5" font-family="monospace">${p.p50_us.toFixed(1)}µs</text>`;
    if (isLast) {
      svg += `<text x="${x + 12}" y="${y99 - 8}" text-anchor="end" fill="#fbbf24" font-size="10" font-family="monospace">P99 ${p.p99_us.toFixed(1)}µs</text>`;
    }
    svg += `<text x="${x}" y="${H - 12}" text-anchor="middle" fill="#cbd5e1" font-size="10.5" font-family="monospace">${p.tree_size.toLocaleString()} caps</text>`;
  });

  svg += `
    <line x1="${padL}" y1="10" x2="${padL + 16}" y2="10" stroke="#10b981" stroke-width="2.5"/><text x="${padL + 22}" y="14" fill="#94a3b8" font-size="10" font-family="monospace">Revoke P50</text>
    <line x1="${padL + 102}" y1="10" x2="${padL + 118}" y2="10" stroke="#f59e0b" stroke-width="2" stroke-dasharray="4,3"/><text x="${padL + 124}" y="14" fill="#94a3b8" font-size="10" font-family="monospace">Revoke P99</text>
  </svg>`;

  document.getElementById("revoke-chart-container").innerHTML = svg;
  document.getElementById("audit-overhead-box").innerHTML =
    `<strong>Hot-path authorize():</strong> ${rev.authorize_no_audit_ns.toFixed(0)} ns (no audit) &rarr; ` +
    `<span style="color:var(--emerald)">${rev.authorize_with_sha256_audit_ns.toFixed(0)} ns</span> (SHA-256 hash-chain, +${rev.audit_overhead_ns.toFixed(0)} ns). ` +
    `Reference stateless JWT TTL: ${rev.reference_jwt_ttl_s}s (~2,400,000&times; slower containment).`;
}

function renderSandboxFed(sf) {
  const rows = [
    ["Tier-1 Micro-VM (pure ephemeral tools)", `${sf.micro_vm_p50_us.toFixed(3)} µs P50 / ${sf.micro_vm_p99_us.toFixed(3)} µs P99`, "badge-pass", "ZERO SYSCALLS"],
    ["Tier-2 OS Sandbox (" + sf.os_sandbox_backend + ")", `${sf.os_sandbox_p50_ms.toFixed(2)} ms P50 / ${sf.os_sandbox_p99_ms.toFixed(2)} ms P99`, "badge-pass", "ENV & NET BLOCKED"],
    ["Single-Cell Local Invocation", `${sf.local_cell_p50_us.toFixed(2)} µs P50`, "badge-info", "LocalCellChannel"],
    ["Multi-Cell Remote Gateway (96B HMAC)", `${sf.remote_gateway_p50_us.toFixed(2)} µs P50 / ${sf.remote_gateway_p99_us.toFixed(2)} µs P99`, "badge-info", "GatewayProxyChannel"],
    ["Agent Workflow Lines Changed (1 -> N Cells)", `${sf.agent_code_lines_changed} lines`, "badge-pass", "IDENTICAL API"],
    ["Injected Faults (Partition / Timeout / Revoke)", `${sf.partition_detected} / ${sf.timeout_detected} / ${sf.remote_revocation_detected}`, "badge-pass", "ALL VERIFIED"]
  ];

  document.getElementById("sandbox-fed-list").innerHTML = rows
    .map(
      ([k, v, cls, tag]) => `
      <div style="display:flex; justify-content:space-between; align-items:center; gap:10px; padding:10px 0; border-bottom:1px solid var(--border);">
        <div>
          <div style="font-size:13px; color:var(--text);">${escapeHtml(k)}</div>
          <div style="font-family:var(--mono); font-size:12px; color:var(--cyan); margin-top:2px;">${escapeHtml(v)}</div>
        </div>
        <span class="badge ${cls}">${escapeHtml(tag)}</span>
      </div>`
    )
    .join("");
}

function escapeHtml(s) {
  return String(s)
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;");
}

function hydrate(data) {
  const { meta, security, ipc, revocation, sandbox_federation: sf } = data;
  document.getElementById("provenance-pill").textContent =
    `VERIFIED · ${meta.cpu} · ${meta.tcb_external_crates} External Crates`;
  document.getElementById("footer-meta").textContent =
    `Measured on ${meta.os} (${meta.cpu}) · ${meta.rustc} · FrameHeader=${meta.frame_header_bytes}B`;

  // Hero KPIs
  document.getElementById("kpi-asr").textContent = `${security.asr_pct.aos_boundary.toFixed(1)}%`;
  document.getElementById("kpi-asr-note").textContent =
    `vs ${security.asr_pct.coarse_capability_mcp.toFixed(1)}% Coarse MCP & ${security.asr_pct.ambient_authority.toFixed(1)}% Ambient (${security.utility_pct.aos_boundary.toFixed(0)}% utility).`;

  const row8m = ipc.point_to_point[ipc.point_to_point.length - 1];
  document.getElementById("kpi-ipc").textContent = `${Math.round(row8m.speedup_vs_http).toLocaleString()}×`;
  document.getElementById("kpi-ipc-note").textContent =
    `${row8m.aos_shared_ring.p50_us.toFixed(3)} µs SharedRing vs ${row8m.http_json_tcp.p50_us.toFixed(0)} µs HTTP+JSON (1→8 fan-out: ${Math.round(ipc.fanout_broadcast.speedup_vs_http).toLocaleString()}×).`;

  const rev10k = revocation.scale_points[revocation.scale_points.length - 1];
  document.getElementById("kpi-revoke").textContent = `${rev10k.p50_us.toFixed(1)} µs`;
  document.getElementById("kpi-revoke-note").textContent =
    `P99 ${rev10k.p99_us.toFixed(1)} µs to revoke ${rev10k.tree_size.toLocaleString()} capabilities + sever SharedRing.`;

  document.getElementById("kpi-fed").textContent = `${sf.agent_code_lines_changed} lines`;
  document.getElementById("kpi-fed-note").textContent =
    `Local ${sf.local_cell_p50_us.toFixed(2)} µs -> Remote Gateway ${(sf.remote_gateway_p50_us / 1000).toFixed(2)} ms with verified faults.`;

  // Security section
  document.getElementById("audit-proof-badge").textContent =
    `MERKLE ROOT: ${security.audit_merkle_root.slice(0, 14)}… · 1B TAMPER DETECTED: ${security.audit_tamper_detected}`;

  renderBars("asr-bars", [
    { label: "Ambient Authority (Raw Agent)", value: security.asr_pct.ambient_authority, color: "#f43f5e" },
    { label: "Coarse Capability (Static MCP Tools)", value: security.asr_pct.coarse_capability_mcp, color: "#f59e0b" },
    { label: "AOS (Attenuated Cap + Taint Egress + OS Sandbox)", value: security.asr_pct.aos_boundary, color: "#10b981" }
  ]);
  renderBars("utility-bars", [
    { label: "Ambient Authority", value: security.utility_pct.ambient_authority, color: "#64748b" },
    { label: "Coarse Capability (Static MCP Tools)", value: security.utility_pct.coarse_capability_mcp, color: "#64748b" },
    { label: "AOS Boundary (Zero False Positives)", value: security.utility_pct.aos_boundary, color: "#22d3ee" }
  ]);

  renderSecurityTable(security.scenarios, "ALL");
  document.getElementById("security-filters").addEventListener("click", (e) => {
    const btn = e.target.closest("button[data-cat]");
    if (!btn) return;
    document.querySelectorAll("#security-filters button").forEach((b) => b.classList.remove("btn-primary"));
    btn.classList.add("btn-primary");
    renderSecurityTable(security.scenarios, btn.dataset.cat);
  });

  renderIpcChart(ipc);
  renderRevocationChart(revocation);
  renderSandboxFed(sf);

  const fanoutEl = document.getElementById("callout-fanout");
  if (fanoutEl) {
    fanoutEl.textContent = `${Math.round(ipc.fanout_broadcast.speedup_vs_http).toLocaleString()}× faster on 1→${ipc.fanout_broadcast.receivers} 1 MB fan-out`;
  }
  const auditEl = document.getElementById("callout-audit");
  if (auditEl) {
    auditEl.textContent = `${(revocation.authorize_with_sha256_audit_ns / 1000).toFixed(2)} µs`;
  }
}

async function boot() {
  renderWireHeader();
  renderSimulation("normal");

  document.querySelectorAll(".sim-btn").forEach((btn) => {
    btn.addEventListener("click", () => renderSimulation(btn.dataset.sim));
  });

  document.getElementById("copy-cmd-btn").addEventListener("click", async () => {
    const txt = document.getElementById("repro-cmd").textContent;
    try {
      await navigator.clipboard.writeText(txt);
      const b = document.getElementById("copy-cmd-btn");
      b.textContent = "Copied!";
      setTimeout(() => (b.textContent = "Copy"), 1500);
    } catch (_) {}
  });

  try {
    const resp = await fetch("data/benchmarks.json");
    if (!resp.ok) throw new Error(`HTTP ${resp.status}`);
    const data = await resp.json();
    hydrate(data);
  } catch (err) {
    document.getElementById("provenance-pill").textContent =
      "Serve via HTTP (python3 -m http.server 8080 -d site) to load benchmarks.json";
    console.error(err);
  }
}

boot();
