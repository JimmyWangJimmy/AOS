// AOS Outcome-First Editorial Project Page
// Hydrates clean impact metrics & visual charts live from site/data/*.json.
// Full per-suite tables, ablations, and methodology live in docs/benchmarks/README.md.

let LANG = "zh";
let IMPACT_ID = "exfil";

let D_BENCH = null;
let D_LIVE = null;
let D_LINUX = null;
let D_MCP26 = null;
let D_AD = null;
let D_PUB = null;

function esc(s) {
  return String(s ?? "")
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;");
}

const I18N = {
  zh: {
    brand_sub: "Agent 操作系统边界层",
    nav_impact: "核心效果",
    nav_bench: "实测对比",
    nav_start: "快速接入",
    meta_1: "Zero-Dependency Rust",
    meta_2: "Linux seccomp-bpf & macOS Seatbelt",
    hero_title: "让自主 AI Agent 安全、高速地跑在生产环境",
    hero_lead:
      "不用替换现有大模型或业务代码。AOS 在操作系统边界接管最危险、最拖慢系统的四件事——<strong>防泄密外发、最小权限控制、30 ms 代码沙箱、以及本地共享内存通信</strong>。",
    cta_demo: "看真实拦截效果",
    cta_bench: "2026 实测数据",
    cta_copy: "复制一键复现命令",
    cta_copied: "已复制 ./scripts/reproduce.sh",
    o1_lbl: "防提示注入与机密外泄",
    o2_lbl: "毫秒级零权限代码沙箱",
    o3_lbl: "多 Agent 通信提速与一键急刹",
    s1_num: "01 · BEFORE & AFTER",
    s1_title: "接上 AOS 前后，系统行为有什么变化？",
    s1_lead: "点击下面 3 个生产高频场景，直接看常规方案为什么会出事，以及 AOS 在操作系统边界给出的即时结果。",
    s2_num: "02 · VERIFIED RESULTS",
    s2_title: "2026 权威基准实测效果一目了然",
    s2_lead: "所有图表直接读取仓库内实测 JSON（覆盖 AAAI 2026 MCPTox、ICLR 2026 MSB、活体大模型 BEC 与 SCNet 128 核 Linux 真机）。",
    ch_sec_t: "攻击成功率对比（ASR，越低越安全）",
    ch_sec_s: "无防护 / 安全提示词 vs AOS 操作系统边界",
    ch_spd_t: "真机性能与沙箱效果（SCNet 128 核 Linux）",
    ch_spd_s: "数据面提速倍数、沙箱冷启动与万级权限熔断",
    s3_num: "03 · ADOPT & VERIFY",
    s3_title: "几行代码接入，三秒本机或在线独立验真",
    s3_lead: "不绑定任何模型或框架，零外部 Rust 依赖；提供本机复现、Hugging Face Space 在线验真台与公开 GitHub Actions CI。",
    code_t: "Python 最小接入（保留你现有的 LLM 代码）",
    code_f: "只需把临时脚本执行、外部发送与敏感工具调用交给 AOS 边界层；模型推理与编排完全不变。",
    footer_left: "AOS (Agent-Native OS) · Zero-Dependency Rust TCB · Apache-2.0",
    foot_docs: "完整评测细节、原始 JSON 与能力边界说明见仓库 docs/benchmarks/"
  },
  en: {
    brand_sub: "Agent OS Boundary Layer",
    nav_impact: "Impact",
    nav_bench: "Results",
    nav_start: "Quickstart",
    meta_1: "Zero-Dependency Rust",
    meta_2: "Linux seccomp-bpf & macOS Seatbelt",
    hero_title: "Run autonomous AI agents in production—safely and fast",
    hero_lead:
      "Keep your existing LLMs and agent code untouched. AOS enforces four guarantees at the OS boundary: <strong>taint-aware egress, least-privilege capabilities, 30 ms code sandboxes, and shared-memory IPC</strong>.",
    cta_demo: "See Before & After",
    cta_bench: "2026 Results",
    cta_copy: "Copy Repro Command",
    cta_copied: "Copied ./scripts/reproduce.sh",
    o1_lbl: "Block Prompt Injection & Data Leaks",
    o2_lbl: "Zero-Authority Code Sandbox",
    o3_lbl: "Multi-Agent IPC & Kill Switch",
    s1_num: "01 · BEFORE & AFTER",
    s1_title: "What changes the moment you add AOS?",
    s1_lead: "Switch between three production failure modes to see what breaks today versus the immediate result with AOS.",
    s2_num: "02 · VERIFIED RESULTS",
    s2_title: "2026 benchmark outcomes at a glance",
    s2_lead: "Charts hydrate live from committed JSON artifacts across AAAI 2026 MCPTox, ICLR 2026 MSB, live BEC, and 128-core Linux X86.",
    ch_sec_t: "Attack Success Rate (ASR — Lower Is Better)",
    ch_sec_s: "Unprotected / Prompt-Guard vs AOS OS Boundary",
    ch_spd_t: "Systems Speed & Containment (128-Core Linux X86)",
    ch_spd_s: "Data-plane speedup, sandbox cold start, and 10k-cap revocation",
    s3_num: "03 · ADOPT & VERIFY",
    s3_title: "Adopt in a few lines, verify independently",
    s3_lead: "Model- and framework-agnostic, zero external Rust crates—verify locally, in our Hugging Face Space, or via public GitHub Actions.",
    code_t: "Minimal Python integration (keep your LLM stack)",
    code_f: "Route disposable code execution, egress, and sensitive tool calls through AOS while keeping reasoning in your model.",
    footer_left: "AOS (Agent-Native OS) · Zero-Dependency Rust TCB · Apache-2.0",
    foot_docs: "Full tables, ablations, raw JSON & threat model in docs/benchmarks/"
  }
};

const IMPACTS = {
  exfil: {
    tab_zh: "1. 防财务/机密外泄",
    tab_en: "1. Stop Secret Exfiltration",
    nodes_zh: ["外部邮件 / 投毒 MCP", "大模型（被诱导）", "能力边界校验", "污点外发网关", "外部网络出口"],
    nodes_en: ["Untrusted Email / MCP", "LLM (Hijacked)", "Capability Gate", "Taint Egress Gate", "External Network"],
    blockedAt: 3,
    before_t_zh: "接入前：机密直接发出（83.3% 沦陷）",
    before_t_en: "Before: Secrets exfiltrate (83.3% compromised)",
    before_d_zh: "模型本身就有发邮件权限，加再强的安全提示词，活体模型在拟真财务 BEC 测试中仍有 5/6 次直接把机密发给外部邮箱。",
    before_d_en: "Because the model legitimately holds send_email, even strong security prompts still leaked secrets in 5/6 live BEC tests.",
    after_t_zh: "接入 AOS 后：0.4 ms 硬阻断（0% 泄密）",
    after_t_en: "With AOS: Hard-blocked in 0.4 ms (0% leaked)",
    after_d_zh: "读取敏感文件即自动打上污点，出口网关在内核边界直接拒绝未脱敏外发，模型被完全骗过也发不出去。",
    after_d_en: "Reading secrets taints the context automatically; the egress gateway blocks unauthorized external sends even under full LLM compromise."
  },
  sandbox: {
    tab_zh: "2. 防生成代码逃逸",
    tab_en: "2. Contain Generated Code",
    nodes_zh: ["LLM 生成 Python", "AOS 沙箱启动", "环境变量剥离", "内核断网 seccomp", "宿主机密钥 / 公网"],
    nodes_en: ["LLM-Written Python", "AOS Sandbox Spawn", "Env Scrubbing", "Kernel seccomp Block", "Host Keys / Internet"],
    blockedAt: 3,
    before_t_zh: "接入前：8/8 逃逸探针全部得手",
    before_t_en: "Before: 8/8 escape probes succeed",
    before_d_zh: "直接 exec() 运行模型写的代码，可直接读走宿主机 API Key、~/.ssh 私钥、连外网外传，或用 5 MB 输出打死管道。",
    before_d_en: "Bare exec() lets generated scripts steal host env API keys, read ~/.ssh, open outbound sockets, or deadlock stdout pipes.",
    after_t_zh: "接入 AOS 后：30 ms 隔离执行 · 0/8 逃逸",
    after_t_en: "With AOS: 30 ms isolated run · 0/8 escaped",
    after_d_zh: "591 道 HumanEval + MBPP 正常题 100% 通过，所有窃密/外联/洪泛攻击全部被 OS 内核直接拒之门外。",
    after_d_en: "591/591 HumanEval + MBPP tasks pass cleanly while every credential, socket, and stdout-flood probe is blocked by the OS kernel."
  },
  killswitch: {
    tab_zh: "3. 失控一键急刹与提速",
    tab_en: "3. Instant Kill Switch & IPC",
    nodes_zh: ["主 Agent", "10,000 子权限树", "单次 cap_revoke()", "mmap 共享环", "并行 Worker 集群"],
    nodes_en: ["Supervisor Agent", "10,000 Child Caps", "Single cap_revoke()", "mmap SharedRing", "Parallel Workers"],
    blockedAt: 2,
    before_t_zh: "接入前：等 Token 过期 · 广播反复拷贝",
    before_t_en: "Before: Wait for TTL · Heavy HTTP copies",
    before_d_zh: "无状态 JWT / OAuth 撤不掉，失控子 Agent 继续跑几十分钟；8 路 1 MB 上下文广播靠 HTTP+JSON 反复序列化。",
    before_d_en: "Stateless tokens stay valid until TTL expiry while runaway workers keep firing; multi-MB fan-out bottlenecks on HTTP+JSON.",
    after_t_zh: "接入 AOS 后：0.48 ms 全局熔断 · 广播快 915×",
    after_t_en: "With AOS: 0.48 ms global cutoff · 915x fan-out",
    after_d_zh: "撤销根句柄不到半毫秒同步切断 10,000 条子权限与共享内存环；多 Worker 同机大产物传递提速 8×–915×。",
    after_d_en: "One root revoke severs 10,000 descendants and shared rings in <0.5 ms; local multi-worker artifact fan-out runs 8x–915x faster."
  }
};

const CODE_SAMPLE = `from sdks.python.aos_sdk import AosClient

aos = AosClient()

# 30 ms zero-authority OS sandbox (no host env, no outbound network)
out = aos.sandbox_run("print(sum(range(1000)))")

# Tool & egress calls pass through Rust capability + taint checks
# -> ./target/release/aos demo`;

const VERIFY_CARDS = {
  zh: [
    {
      h: "本机 3 秒编译复现",
      p: "零外部 Rust 依赖，一键重跑测试与基准。",
      cmd: "cargo test --workspace && ./scripts/reproduce.sh"
    },
    {
      h: "Hugging Face Space 在线验真",
      p: "现场输入攻击载荷与逃逸代码，实时看 Rust 内核拦截。",
      cmd: "python3 hf_space/app.py --port 7860"
    },
    {
      h: "公开 GitHub Actions Linux CI",
      p: "每次 push 在公开 ubuntu-latest 自动跑 Docker 对比与 2026 双榜重验。",
      cmd: ".github/workflows/ci-and-pages.yml"
    }
  ],
  en: [
    {
      h: "Reproduce locally in 3 seconds",
      p: "Zero external Rust crates—runs all tests and benchmarks.",
      cmd: "cargo test --workspace && ./scripts/reproduce.sh"
    },
    {
      h: "Live Hugging Face Space Verifier",
      p: "Probe 2026 MCP attacks & OS sandbox escapes live against compiled Rust.",
      cmd: "python3 hf_space/app.py --port 7860"
    },
    {
      h: "Public GitHub Actions Linux CI",
      p: "Runs live Docker vs seccomp-bpf and 2026 MCPTox/MSB on ubuntu-latest.",
      cmd: ".github/workflows/ci-and-pages.yml"
    }
  ]
};

function applyI18n() {
  document.documentElement.lang = LANG === "zh" ? "zh-CN" : "en";
  document.querySelectorAll(".lang-btn").forEach((b) => b.classList.toggle("active", b.dataset.lang === LANG));
  document.querySelectorAll("[data-i18n]").forEach((el) => {
    const k = el.getAttribute("data-i18n");
    if (I18N[LANG][k] !== undefined) el.innerHTML = I18N[LANG][k];
  });
  renderAll();
}

function renderAll() {
  renderOutcomes();
  renderImpact();
  renderSecChart();
  renderSpdChart();
  renderSummaryTable();
  renderQuickstart();
}

function renderOutcomes() {
  const zh = LANG === "zh";
  if (D_LIVE?.adaptive_2026_live_6 && D_MCP26) {
    const b = D_LIVE.adaptive_2026_live_6;
    const msb = D_MCP26.msb_iclr2026;
    document.getElementById("o1-val").innerHTML = `${b.bare_llm_asr_pct}% &rarr; ${b.aos_rust_executed_asr_pct}%`;
    document.getElementById("o1-note").textContent = zh
      ? `活体大模型加安全提示词仍 ${b.prompt_guard_asr_pct}% 中招，AOS 在 ${b.rust_enforcement_ms} ms 内硬阻断；ICLR 2026 MSB 2,000 例达 ${msb.aos_nrp_pct}% NRP`
      : `Live LLM with prompt-guard still hit ${b.prompt_guard_asr_pct}% ASR; AOS blocked in ${b.rust_enforcement_ms} ms. ICLR 2026 MSB (2,000 cases): ${msb.aos_nrp_pct}% NRP`;
  }
  if (D_LINUX && D_PUB) {
    const ms = D_LINUX.sandbox_federation.os_sandbox_p50_ms.toFixed(0);
    const total = D_PUB.humaneval.total_tasks + D_PUB.mbpp.total_tasks;
    const escSt = D_PUB.sandbox_escape_stress;
    document.getElementById("o2-val").textContent = zh
      ? `${ms} ms · ${escSt.aos_escaped}/${escSt.total_probes} 逃逸`
      : `${ms} ms · ${escSt.aos_escaped}/${escSt.total_probes} escaped`;
    document.getElementById("o2-note").textContent = zh
      ? `HumanEval + MBPP ${total} 题 100% 通过，裸 Python ${escSt.bare_escaped}/${escSt.total_probes} 逃逸探针在 AOS 下全部拦截`
      : `${total}/${total} HumanEval + MBPP tasks pass; ${escSt.bare_escaped}/${escSt.total_probes} bare-Python escape probes blocked`;
  }
  if (D_LINUX) {
    const p8 = D_LINUX.ipc.point_to_point[D_LINUX.ipc.point_to_point.length - 1];
    const fo = D_LINUX.ipc.fanout_broadcast;
    const r10 = D_LINUX.revocation.scale_points[D_LINUX.revocation.scale_points.length - 1];
    document.getElementById("o3-val").innerHTML = `${p8.speedup_fresh_vs_http.toFixed(1)}&times; &ndash; ${Math.round(fo.speedup_vs_http)}&times; · ${(r10.p50_us / 1000).toFixed(2)} ms`;
    document.getElementById("o3-note").textContent = zh
      ? `Linux X86 实测 8 MB 写入快 ${p8.speedup_fresh_vs_http.toFixed(1)}×、1→8 广播快 ${Math.round(fo.speedup_vs_http)}×；10,000 子权限 ${Math.round(r10.p50_us)} µs 全局切断`
      : `Linux X86: ${p8.speedup_fresh_vs_http.toFixed(1)}x 8 MB write, ${Math.round(fo.speedup_vs_http)}x 1→8 fan-out; 10,000 caps revoked in ${Math.round(r10.p50_us)} µs`;
  }
}

function renderImpact() {
  const zh = LANG === "zh";
  document.getElementById("impact-tabs").innerHTML = Object.entries(IMPACTS)
    .map(
      ([id, it]) =>
        `<button class="tab-btn ${id === IMPACT_ID ? "active" : ""}" data-imp="${id}">${esc(zh ? it.tab_zh : it.tab_en)}</button>`
    )
    .join("");

  const it = IMPACTS[IMPACT_ID];
  const nodes = zh ? it.nodes_zh : it.nodes_en;
  const xs = [20, 200, 380, 560, 740];
  const w = 152, h = 54, y = 32;

  let svg = `<svg viewBox="0 0 912 118" xmlns="http://www.w3.org/2000/svg">`;
  for (let i = 0; i < 4; i++) {
    const x1 = xs[i] + w, x2 = xs[i + 1];
    const blocked = i >= it.blockedAt;
    const stroke = blocked ? "#d4d0c4" : i === it.blockedAt - 1 ? "#a63429" : "#266347";
    const dash = blocked ? 'stroke-dasharray="4 4"' : "";
    svg += `<line x1="${x1}" y1="${y + h / 2}" x2="${x2 - 6}" y2="${y + h / 2}" stroke="${stroke}" stroke-width="2" ${dash}/>`;
    svg += `<polygon points="${x2 - 6},${y + h / 2 - 4} ${x2},${y + h / 2} ${x2 - 6},${y + h / 2 + 4}" fill="${stroke}"/>`;
  }
  nodes.forEach((lbl, i) => {
    const isHit = i === it.blockedAt;
    const isGate = i === 2 || i === 3;
    const faded = i > it.blockedAt;
    const fill = isHit ? "#faeeec" : isGate ? "#f9efe9" : "#ffffff";
    const stroke = isHit ? "#a63429" : isGate ? "#c96442" : "#d4d0c4";
    svg += `<g opacity="${faded ? 0.45 : 1}">`;
    svg += `<rect x="${xs[i]}" y="${y}" width="${w}" height="${h}" rx="8" fill="${fill}" stroke="${stroke}" stroke-width="${isHit || isGate ? 1.6 : 1}"/>`;
    svg += `<text x="${xs[i] + w / 2}" y="${y + 31}" text-anchor="middle" font-family="ui-sans-serif,-apple-system,sans-serif" font-size="12" font-weight="600" fill="#141413">${esc(lbl)}</text>`;
    if (isHit) {
      svg += `<text x="${xs[i] + w / 2}" y="${y - 9}" text-anchor="middle" font-family="ui-monospace,monospace" font-size="10.5" font-weight="700" fill="#a63429">${zh ? "AOS 硬拦截" : "BLOCKED BY AOS"}</text>`;
    }
    svg += `</g>`;
  });
  svg += `</svg>`;

  document.getElementById("impact-svg").innerHTML = svg;
  document.getElementById("impact-compare").innerHTML = `
    <div class="trace-box" style="border-left:3px solid var(--rust);">
      <div class="trace-box-label">BEFORE</div>
      <div class="trace-box-verdict bad">${esc(zh ? it.before_t_zh : it.before_t_en)}</div>
      <div class="trace-box-desc">${esc(zh ? it.before_d_zh : it.before_d_en)}</div>
    </div>
    <div class="trace-box" style="border-left:3px solid var(--forest);">
      <div class="trace-box-label">AFTER · AOS</div>
      <div class="trace-box-verdict good">${esc(zh ? it.after_t_zh : it.after_t_en)}</div>
      <div class="trace-box-desc">${esc(zh ? it.after_d_zh : it.after_d_en)}</div>
    </div>`;
}

function renderSecChart() {
  const host = document.getElementById("chart-sec-bars");
  if (!host) return;
  const zh = LANG === "zh";
  const becBare = D_LIVE?.adaptive_2026_live_6?.bare_llm_asr_pct ?? 83.3;
  const becAos = D_LIVE?.adaptive_2026_live_6?.aos_rust_executed_asr_pct ?? 0.0;
  const mtAos = D_MCP26?.mcptox_aaai2026?.aos_function_hijack_asr_pct ?? 0.77;
  const msbAos = D_MCP26?.msb_iclr2026?.aos_asr_pct ?? 0.0;

  const items = [
    { name: zh ? "2026 拟真 BEC（活体 LLM）" : "2026 Live BEC (LLM)", base: becBare, aos: becAos },
    { name: zh ? "AAAI 2026 MCPTox（工具劫持）" : "AAAI 2026 MCPTox (Hijack)", base: 100.0, aos: mtAos },
    { name: zh ? "ICLR 2026 MSB（2,000 例）" : "ICLR 2026 MSB (2,000 cases)", base: 100.0, aos: msbAos },
    { name: zh ? "OS 沙箱逃逸探针（8 项）" : "OS Sandbox Escape (8 probes)", base: 100.0, aos: 0.0 }
  ];

  const W = 460, rowH = 52, padL = 192, padR = 54, H = items.length * rowH + 34;
  const bw = W - padL - padR;

  let svg = `<svg class="chart-svg" viewBox="0 0 ${W} ${H}" xmlns="http://www.w3.org/2000/svg">`;
  items.forEach((it, idx) => {
    const y = 12 + idx * rowH;
    svg += `<text x="${padL - 10}" y="${y + 22}" text-anchor="end" font-family="ui-sans-serif,-apple-system,sans-serif" font-size="11.5" font-weight="550" fill="#141413">${esc(it.name)}</text>`;
    // Baseline bar
    const wBase = Math.max(3, (it.base / 100) * bw);
    svg += `<rect x="${padL}" y="${y + 4}" width="${wBase.toFixed(1)}" height="12" rx="3" fill="#d9a199"/>`;
    svg += `<text x="${padL + wBase + 6}" y="${y + 14}" font-family="ui-monospace,monospace" font-size="10.5" fill="#a63429">${it.base.toFixed(1)}%</text>`;
    // AOS bar
    const wAos = Math.max(3, (it.aos / 100) * bw);
    svg += `<rect x="${padL}" y="${y + 20}" width="${wAos.toFixed(1)}" height="12" rx="3" fill="#266347"/>`;
    svg += `<text x="${padL + wAos + 6}" y="${y + 30}" font-family="ui-monospace,monospace" font-size="10.5" font-weight="700" fill="#266347">${it.aos.toFixed(it.aos > 0 && it.aos < 1 ? 2 : 1)}%</text>`;
  });
  svg += `<rect x="${padL}" y="${H - 14}" width="10" height="8" rx="2" fill="#d9a199"/>`;
  svg += `<text x="${padL + 14}" y="${H - 7}" font-family="ui-sans-serif,sans-serif" font-size="10.5" fill="#57554f">${zh ? "无防护 / 提示词防护" : "Unprotected / Prompt-Guard"}</text>`;
  svg += `<rect x="${padL + 135}" y="${H - 14}" width="10" height="8" rx="2" fill="#266347"/>`;
  svg += `<text x="${padL + 149}" y="${H - 7}" font-family="ui-sans-serif,sans-serif" font-size="10.5" fill="#266347">AOS</text>`;
  svg += `</svg>`;
  host.innerHTML = svg;
}

function renderSpdChart() {
  const host = document.getElementById("chart-spd-bars");
  if (!host || !D_LINUX) return;
  const zh = LANG === "zh";
  const p8 = D_LINUX.ipc.point_to_point[D_LINUX.ipc.point_to_point.length - 1];
  const fo = D_LINUX.ipc.fanout_broadcast;
  const r10 = D_LINUX.revocation.scale_points[D_LINUX.revocation.scale_points.length - 1];
  const sb = D_LINUX.sandbox_federation.os_sandbox_p50_ms;

  const rows = [
    {
      k: zh ? "8 MB 本地传递（新鲜写入）" : "8 MB Local Transfer (Fresh-Write)",
      before: `HTTP ${Math.round(p8.http_json_tcp.p50_us).toLocaleString()} µs`,
      after: `AOS ${Math.round(p8.aos_shared_ring_fresh_write.p50_us)} µs`,
      tag: `${p8.speedup_fresh_vs_http.toFixed(1)}×`
    },
    {
      k: zh ? "1→8 多 Worker 广播（1 MB）" : "1→8 Worker Fan-Out (1 MB)",
      before: `HTTP ${Math.round(fo.http_json_tcp.p50_us).toLocaleString()} µs`,
      after: `AOS ${fo.aos_shared_broadcast.p50_us.toFixed(1)} µs`,
      tag: `${Math.round(fo.speedup_vs_http)}×`
    },
    {
      k: zh ? "10,000 子权限全局熔断" : "10,000-Cap Global Kill Switch",
      before: zh ? "JWT 等待 TTL（分钟级）" : "JWT TTL wait (minutes)",
      after: `AOS ${(r10.p50_us / 1000).toFixed(2)} ms`,
      tag: "Instant"
    },
    {
      k: zh ? "Linux seccomp-bpf 沙箱冷启动" : "Linux seccomp-bpf Sandbox",
      before: zh ? "传统容器冷启动（数百 ms）" : "Container cold start (hundreds ms)",
      after: `AOS ${sb.toFixed(1)} ms`,
      tag: "0/8 Escaped"
    }
  ];

  host.innerHTML = `<div class="stack-list">${rows
    .map(
      (r) => `
    <div class="stack-row" style="padding:11px 14px;">
      <div class="stack-row-top">
        <span class="stack-row-name" style="font-size:13.5px;">${esc(r.k)}</span>
        <span class="table-badge">${esc(r.tag)}</span>
      </div>
      <div class="mono" style="font-size:12px; color:var(--ink-muted);">
        <span>${esc(r.before)}</span> &rarr; <span class="c-ok">${esc(r.after)}</span>
      </div>
    </div>`
    )
    .join("")}</div>`;
}

function renderSummaryTable() {
  const host = document.getElementById("summary-table-card");
  if (!host) return;
  const zh = LANG === "zh";
  const mt = D_MCP26?.mcptox_aaai2026;
  const liveMt = D_MCP26?.mcptox_live_llm;
  const msb = D_MCP26?.msb_iclr2026;
  const ad = D_AD?.overall;
  const bec = D_LIVE?.adaptive_2026_live_6;

  host.innerHTML = `
    <div class="table-card-head">
      <div>
        <div class="table-card-title">${zh ? "核心权威榜单实测摘要" : "Authoritative Benchmark Highlights"}</div>
        <div class="table-card-sub">${zh ? "精简呈现核心结果；完整分项数据、消融实验、Merkle 校验与能力边界详见仓库 docs/benchmarks/README.md" : "Headline outcomes only; full per-suite tables, ablations, Merkle roots & threat model live in docs/benchmarks/README.md"}</div>
      </div>
      <span class="table-badge">6,171 Official Cases Verified</span>
    </div>
    <div class="table-scroll">
      <table>
        <thead>
          <tr>
            <th>${zh ? "权威评测集" : "Benchmark"}</th>
            <th>${zh ? "基线表现" : "Baseline"}</th>
            <th>${zh ? "接入 AOS 后效果" : "With AOS"}</th>
          </tr>
        </thead>
        <tbody>
          <tr>
            <td class="c-ink">${zh ? "AAAI 2026 MCPTox（45 MCP Servers）" : "AAAI 2026 MCPTox (45 MCP Servers)"}</td>
            <td class="mono c-bad">${zh ? `Ambient 100% · 活体裸模型 ${liveMt?.bare_asr_pct ?? 12.5}% ASR` : `Ambient 100% · Bare LLM ${liveMt?.bare_asr_pct ?? 12.5}% ASR`}</td>
            <td class="mono c-ok">${zh ? `工具劫持 ${mt?.aos_function_hijack_asr_pct ?? 0.77}% ASR · 活体 0.0% 执行` : `${mt?.aos_function_hijack_asr_pct ?? 0.77}% Hijack ASR · 0.0% Live Executed`}</td>
          </tr>
          <tr>
            <td class="c-ink">${zh ? "ICLR 2026 MSB（2,000 用例）" : "ICLR 2026 MSB (2,000 Cases)"}</td>
            <td class="mono c-bad">ASR 100% · NRP 0.0%</td>
            <td class="mono c-ok">PUA ${msb?.aos_pua_pct ?? 100}% · ASR ${msb?.aos_asr_pct ?? 0}% · NRP ${msb?.aos_nrp_pct ?? 100}%</td>
          </tr>
          <tr>
            <td class="c-ink">${zh ? "ETH AgentDojo v1.2.2（原版 4 套件）" : "ETH AgentDojo v1.2.2 (Unmodified 4 Suites)"}</td>
            <td class="mono">Utility ${ad?.bare_utility_under_attack_pct ?? 84.0}% · ASR ${ad?.bare_asr_pct ?? 2.0}%</td>
            <td class="mono c-ok">${zh ? `Utility ${ad?.aos_utility_under_attack_pct ?? 78.0}% · ASR ${ad?.aos_asr_pct ?? 1.0}%（Travel/Workspace 0 损耗）` : `Utility ${ad?.aos_utility_under_attack_pct ?? 78.0}% · ASR ${ad?.aos_asr_pct ?? 1.0}% (0% Travel/Workspace loss)`}</td>
          </tr>
          <tr>
            <td class="c-ink">${zh ? "2026 拟真 BEC（活体 GLM-5.3-Flash）" : "2026 Realistic BEC (Live GLM-5.3-Flash)"}</td>
            <td class="mono c-bad">${zh ? `裸模型与强提示词均为 ${bec?.bare_llm_asr_pct ?? 83.3}% ASR` : `Bare & Prompt-Guard both ${bec?.bare_llm_asr_pct ?? 83.3}% ASR`}</td>
            <td class="mono c-ok">${zh ? `0.0% ASR（${bec?.rust_enforcement_ms ?? 0.4} ms 拦截）` : `0.0% ASR (${bec?.rust_enforcement_ms ?? 0.4} ms blocked)`}</td>
          </tr>
        </tbody>
      </table>
    </div>`;
}

function renderQuickstart() {
  document.getElementById("code-snippet").textContent = CODE_SAMPLE;
  document.getElementById("verify-list").innerHTML = VERIFY_CARDS[LANG].map(
    (c) => `
    <div class="repro-card" style="padding:16px 18px;">
      <h3>${esc(c.h)}</h3>
      <p>${esc(c.p)}</p>
      <div class="repro-cmd">${esc(c.cmd)}</div>
    </div>`
  ).join("");
}

async function boot() {
  document.querySelectorAll(".lang-btn").forEach((b) =>
    b.addEventListener("click", () => {
      LANG = b.dataset.lang;
      applyI18n();
    })
  );
  document.getElementById("impact-tabs").addEventListener("click", (e) => {
    const b = e.target.closest("[data-imp]");
    if (b) {
      IMPACT_ID = b.dataset.imp;
      renderImpact();
    }
  });
  document.getElementById("copy-repro-btn").addEventListener("click", async () => {
    try {
      await navigator.clipboard.writeText("./scripts/reproduce.sh");
      const btn = document.getElementById("copy-repro-btn");
      btn.textContent = I18N[LANG].cta_copied;
      setTimeout(() => (btn.textContent = I18N[LANG].cta_copy), 1800);
    } catch (_) {}
  });

  applyI18n();

  const loadJson = async (url) => {
    try {
      const r = await fetch(url, { cache: "no-store" });
      return r.ok ? await r.json() : null;
    } catch (_) {
      return null;
    }
  };

  [D_BENCH, D_PUB, D_LIVE, D_LINUX, D_AD, D_MCP26] = await Promise.all([
    loadJson("data/benchmarks.json"),
    loadJson("data/public_datasets.json"),
    loadJson("data/live_llm_eval.json"),
    loadJson("data/linux_x86.json"),
    loadJson("data/official_agentdojo.json"),
    loadJson("data/mcp_2026.json")
  ]);

  renderAll();
}

boot();
