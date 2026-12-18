//! One private subprocess per workflow. Only the trusted host writes commands.
//! Scopes are opaque SHA-256 digests of the host's canonical request fields.
use aos_kernel::{AgentCell, AgentRole, DeriveRequest};
use aos_proto::{json_escape, taint, Rights, Scope};
use std::io::{self, BufRead, Write};

fn digest(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|b| b.is_ascii_hexdigit())
}

pub fn serve() {
    let stdin = io::stdin();
    let mut lines = stdin.lock().lines();
    let Some(Ok(scope)) = lines.next() else {
        return;
    };
    // Plain digests remain the v0.1 send protocol. Read sessions cannot
    // mint egress permissions or switch operation after initialization.
    let (scope, rights, external) = match scope.strip_prefix("read:") {
        Some(value) => (value.to_owned(), Rights::READ, false),
        None => (scope, Rights::EGRESS, true),
    };
    if !digest(&scope) {
        return;
    }
    // Handles never cross this process boundary. This seed is not an authentication key.
    let cell = AgentCell::new(1, b"local-guard");
    let owner = cell.create_agent("host", AgentRole::Supervisor);
    let worker = cell.create_agent("worker", AgentRole::Worker);
    let scope = Scope::Tool(scope);
    let root = cell.grant_root(
        owner,
        rights.union(Rights::DELEGATE),
        scope.clone(),
        300_000,
        32,
    );
    let Ok(cap) = cell.cap_derive(
        owner,
        root,
        DeriveRequest {
            to_agent: worker,
            rights,
            scope,
            ttl_ms: 300_000,
            budget: 32,
        },
    ) else {
        return;
    };
    println!(r#"{{"ready":true}}"#);
    if io::stdout().flush().is_err() {
        return;
    }
    for line in lines.map_while(Result::ok) {
        match line.as_str() {
            "secret" if external => {
                if cell
                    .taint_agent(worker, taint::SECRET_DATA, "host classified read")
                    .is_err()
                {
                    return;
                }
                println!(r#"{{"marked":true}}"#);
            }
            "revoke" => {
                let Ok(count) = cell.cap_revoke(root, true) else {
                    return;
                };
                println!(r#"{{"revoked":{count}}}"#);
            }
            "audit" => {
                let Ok((records, root)) = cell.verify_audit() else {
                    return;
                };
                println!(r#"{{"records":{records},"root":"{root}"}}"#);
            }
            target if digest(target) => {
                match cell.authorize(worker, cap, rights, target, external, 0) {
                    Ok(seq) => println!(r#"{{"allowed":true,"seq":{seq}}}"#),
                    Err(error) => println!(
                        r#"{{"allowed":false,"reason":{}}}"#,
                        json_escape(&format!("{error:?}"))
                    ),
                }
            }
            _ => return,
        }
        if io::stdout().flush().is_err() {
            return;
        }
    }
}
