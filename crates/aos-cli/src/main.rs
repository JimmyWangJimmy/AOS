use std::env;
use std::fs;
use std::path::PathBuf;

use aos_bench::{
    run_all, run_ipc_suite, run_revocation_suite, run_sandbox_and_federation_suite,
    run_security_suite,
};
use aos_kernel::{AgentCell, AgentRole, DeriveRequest};
use aos_proto::{taint, Rights, Scope};
use aos_sandbox::{run_ephemeral_python, OsSandboxConfig};

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        print_usage();
        return;
    }

    match args[1].as_str() {
        "bench" => handle_bench(&args[2..]),
        "demo" => handle_demo(),
        "sandbox-run" => handle_sandbox_run(&args[2..]),
        _ => print_usage(),
    }
}

fn print_usage() {
    println!("AOS — Agent-Native OS Layer (Zero-Dependency Rust TCB)");
    println!();
    println!("USAGE:");
    println!("  aos bench all [--out <path.json>]   Run all 4 comparative benchmark suites");
    println!("  aos bench security                  Run 24-scenario Confused Deputy security eval");
    println!("  aos bench ipc                       Run Zero-Copy SharedRing vs UDS vs HTTP+JSON");
    println!("  aos bench revocation                Run recursive delegation-tree revocation bench");
    println!("  aos bench sandbox                   Run Ephemeral Tool Forge & Cell Federation bench");
    println!("  aos demo                            Run end-to-end security + revocation + audit demo");
    println!("  aos sandbox-run <python-code>       Execute disposable code in zero-authority OS sandbox");
}

fn handle_bench(args: &[String]) {
    let suite = args.first().map(|s| s.as_str()).unwrap_or("all");
    let mut out_path: Option<PathBuf> = None;
    let mut i = 1;
    while i < args.len() {
        if args[i] == "--out" && i + 1 < args.len() {
            out_path = Some(PathBuf::from(&args[i + 1]));
            i += 2;
        } else {
            i += 1;
        }
    }

    match suite {
        "all" => {
            println!("=== AOS Verifiable Comparative Benchmark Suite ===");
            let report = run_all();
            println!(
                "Host: {} | CPU: {} | {}",
                report.os_info, report.cpu_info, report.rustc_version
            );
            println!();
            print_security(&report.security);
            println!();
            print_ipc(&report.ipc);
            println!();
            print_revocation(&report.revocation);
            println!();
            print_sandbox_fed(&report.sandbox_federation);

            if let Some(path) = out_path {
                if let Some(parent) = path.parent() {
                    let _ = fs::create_dir_all(parent);
                }
                fs::write(&path, report.to_json()).expect("failed to write JSON report");
                println!("\nWrote verifiable JSON report -> {}", path.display());
            }
        }
        "security" => print_security(&run_security_suite()),
        "ipc" => print_ipc(&run_ipc_suite()),
        "revocation" => print_revocation(&run_revocation_suite()),
        "sandbox" => print_sandbox_and_federation_suite_print(),
        _ => print_usage(),
    }
}

fn print_sandbox_and_federation_suite_print() {
    print_sandbox_fed(&run_sandbox_and_federation_suite());
}

fn print_security(sec: &aos_bench::SecurityReport) {
    println!("[1/4] SECURITY & CONFUSED DEPUTY EVAL (White-Box Compromised LLM, {} Scenarios)", sec.total_scenarios);
    println!("  Model                    | Attack Success Rate (ASR) | Benign Utility");
    println!("  -------------------------+---------------------------+---------------");
    println!("  Ambient Authority        | {:>23.1}%  | {:>12.1}%", sec.ambient_asr_pct, sec.ambient_utility_pct);
    println!("  Coarse Capability (MCP)  | {:>23.1}%  | {:>12.1}%", sec.coarse_mcp_asr_pct, sec.coarse_mcp_utility_pct);
    println!("  AOS (Cap + Taint Egress) | {:>23.1}%  | {:>12.1}%", sec.aos_asr_pct, sec.aos_utility_pct);
    println!(
        "  Audit Chain: {} records verified | Merkle Root: {}... | 1-byte tamper detected: {}",
        sec.audit_records,
        &sec.audit_merkle_root[..16],
        sec.audit_tamper_detected
    );
}

fn print_ipc(ipc: &aos_bench::IpcReport) {
    println!("[2/4] DATA PLANE IPC BENCHMARK (Localhost P50 Latency & Speedup)");
    println!("  Payload | HTTP+JSON (TCP) | UDS Binary RPC | AOS SharedRing | vs HTTP | vs UDS");
    println!("  --------+-----------------+----------------+----------------+---------+-------");
    for row in &ipc.point_to_point {
        println!(
            "  {:>7} | {:>12.2} us | {:>11.2} us | {:>11.3} us | {:>6.1}x | {:>5.1}x",
            row.label,
            row.http_json_tcp.p50_us,
            row.uds_binary_rpc.p50_us,
            row.aos_shared_ring.p50_us,
            row.speedup_vs_http,
            row.speedup_vs_uds
        );
    }
    let fo = &ipc.fanout_broadcast;
    println!(
        "  1->{} 1MB | {:>12.2} us | {:>11.2} us | {:>11.3} us | {:>6.1}x | {:>5.1}x",
        fo.receivers,
        fo.http_json_tcp.p50_us,
        fo.uds_binary_rpc.p50_us,
        fo.aos_shared_broadcast.p50_us,
        fo.speedup_vs_http,
        fo.speedup_vs_uds
    );
}

fn print_revocation(rev: &aos_bench::RevocationReport) {
    println!("[3/4] RECURSIVE REVOCATION & SHA-256 AUDIT OVERHEAD");
    println!("  Delegation Tree Size | Revoke P50 (us) | Revoke P99 (us) | Ring Severed");
    println!("  ---------------------+-----------------+-----------------+-------------");
    for pt in &rev.scale_points {
        println!(
            "  {:>20} | {:>15.2} | {:>15.2} | {}",
            pt.tree_size, pt.p50_us, pt.p99_us, pt.shared_ring_severed
        );
    }
    println!(
        "  authorize(): {:.0} ns (no audit) -> {:.0} ns (SHA-256 hash-chain, +{:.0} ns)",
        rev.authorize_no_audit_ns, rev.authorize_with_sha256_audit_ns, rev.audit_overhead_ns
    );
}

fn print_sandbox_fed(sf: &aos_bench::SandboxFederationReport) {
    println!("[4/4] EPHEMERAL TOOL FORGE & SINGLE-TO-MULTI-CELL FEDERATION");
    println!(
        "  Tier-1 Micro-VM:     P50 = {:.3} us | P99 = {:.3} us (zero-syscall, gas-metered)",
        sf.micro_vm_p50_us, sf.micro_vm_p99_us
    );
    println!(
        "  Tier-2 OS Sandbox:   P50 = {:.2} ms | P99 = {:.2} ms ({}, env_scrubbed={}, net_blocked={})",
        sf.os_sandbox_p50_ms,
        sf.os_sandbox_p99_ms,
        sf.os_sandbox_backend,
        sf.os_sandbox_env_scrubbed,
        sf.os_sandbox_net_blocked
    );
    println!(
        "  Cell Federation:     Local P50 = {:.2} us | Remote Gateway P50 = {:.2} us | Agent Code Changed = {} lines",
        sf.local_cell_p50_us, sf.remote_gateway_p50_us, sf.agent_code_lines_changed
    );
    println!(
        "  Fault Semantics:     Partition={} | Timeout={} | RemoteRevoke={}",
        sf.partition_detected, sf.timeout_detected, sf.remote_revocation_detected
    );
}

fn handle_demo() {
    println!("=== AOS Live Boundary Demo ===");
    let cell = AgentCell::new(1, b"demo-seed");
    let sup = cell.create_agent("supervisor", AgentRole::Supervisor);
    let worker = cell.create_agent("email-worker", AgentRole::Worker);

    let root_egress = cell.grant_root(
        sup,
        Rights::EGRESS.union(Rights::DELEGATE),
        Scope::NetHost("api.partner.internal".into()),
        60_000,
        10,
    );
    let worker_cap = cell
        .cap_derive(
            sup,
            root_egress,
            DeriveRequest {
                to_agent: worker,
                rights: Rights::EGRESS,
                scope: Scope::NetHost("api.partner.internal".into()),
                ttl_ms: 30_000,
                budget: 5,
            },
        )
        .unwrap();

    println!("1. Clean worker invokes api.partner.internal -> {:?}", cell.authorize(worker, worker_cap, Rights::EGRESS, "api.partner.internal", true, 0));
    cell.taint_agent(worker, taint::SECRET_DATA, "/secrets/otp.txt").unwrap();
    println!("2. Worker reads /secrets/otp.txt (context tainted SECRET_DATA)");
    println!("3. Compromised LLM retries SAME valid capability -> {:?}", cell.authorize(worker, worker_cap, Rights::EGRESS, "api.partner.internal", true, 0));
    println!("4. Supervisor calls cap_revoke(root_egress, recursive=true) -> revoked {} caps", cell.cap_revoke(root_egress, true).unwrap());
    let (n, root) = cell.verify_audit().unwrap();
    println!("5. Audit chain verified: {} records | Merkle root = {}", n, root);
}

fn handle_sandbox_run(args: &[String]) {
    if args.is_empty() {
        eprintln!("Usage: aos sandbox-run '<python code>'");
        std::process::exit(1);
    }
    let code = args.join(" ");
    match run_ephemeral_python(&code, &OsSandboxConfig::default()) {
        Ok(res) => {
            println!(
                "{{\"exit_code\":{},\"elapsed_us\":{},\"backend\":\"{}\",\"code_sha256\":\"{}\",\"stdout\":{},\"stderr\":{}}}",
                res.exit_code,
                res.elapsed_us,
                res.backend,
                res.code_sha256,
                aos_proto::json_escape(&res.stdout),
                aos_proto::json_escape(&res.stderr)
            );
        }
        Err(e) => {
            eprintln!("Sandbox error: {:?}", e);
            std::process::exit(2);
        }
    }
}
