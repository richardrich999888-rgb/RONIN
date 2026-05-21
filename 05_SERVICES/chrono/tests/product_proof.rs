use std::{
    fs,
    net::TcpListener,
    path::Path,
    process::{Child, Command, Stdio},
    thread,
    time::{Duration, Instant},
};

use base64::{engine::general_purpose::STANDARD, Engine};
use ed25519_dalek::{Signer, SigningKey};
use rand::rngs::OsRng;
use serde_json::json;
use sha2::{Digest, Sha256};

struct ChildGuard {
    child: Child,
}

impl Drop for ChildGuard {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[test]
fn aip_identity_chrono_append_offline_verify_tamper_fails() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let services_dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("services dir");
    let repo_root = services_dir.parent().expect("repo root");
    let aip_port = free_port();
    let chrono_port = free_port();
    let service_token = "integration-admin-token";

    let _aip = start_aip(services_dir, tmp.path(), aip_port, service_token);
    let _chrono = start_chrono(env!("CARGO_MANIFEST_DIR"), tmp.path(), chrono_port);

    wait_for_health(aip_port, "aip");
    wait_for_health(chrono_port, "chrono");

    let agent_id = "550e8400-e29b-41d4-a716-446655440000";
    let identity = curl_json(
        "POST",
        &format!("http://127.0.0.1:{aip_port}/v1/identity/issue"),
        Some(json!({
            "agent_id": agent_id,
            "agent_type": "service",
            "ttl_seconds": 3600
        })),
        &[("Authorization", &format!("Bearer {service_token}"))],
    );
    assert!(
        identity["token"].as_str().is_some(),
        "identity token issued"
    );

    let trace_id = "11111111-1111-4111-8111-111111111111";
    let begin = curl_json(
        "POST",
        &format!("http://127.0.0.1:{chrono_port}/v1/trace/begin"),
        Some(json!({
            "trace_id": trace_id,
            "metadata": {"agent_id": agent_id}
        })),
        &[],
    );
    assert_eq!(begin["trace_id"], trace_id);

    let action_payload = json!({
        "action": "demo.action",
        "agent_id": agent_id
    })
    .to_string();
    let action_signing_key = SigningKey::generate(&mut OsRng);
    let action_signature = STANDARD.encode(
        action_signing_key
            .sign(action_payload.as_bytes())
            .to_bytes(),
    );
    let action_public_key = STANDARD.encode(action_signing_key.verifying_key().to_bytes());

    let append = curl_json(
        "POST",
        &format!("http://127.0.0.1:{chrono_port}/v1/trace/append"),
        Some(json!({
            "trace_id": trace_id,
            "event": "agent_action",
            "data": {
                "payload": action_payload,
                "signature": action_signature,
                "public_key": action_public_key
            }
        })),
        &[],
    );
    assert_eq!(append["sequence"], 2);

    let artifact_path = tmp.path().join("artifact.json");
    let tampered_path = tmp.path().join("tampered-artifact.json");
    let public_key_path = tmp.path().join("public-key.hex");
    write_verifier_artifact(&append, &artifact_path, &public_key_path);

    let verifier = repo_root.join("09_TOOLS/verify_offline.py");
    let pass = run_verifier(&verifier, &artifact_path, &public_key_path);
    assert!(
        pass.status.success(),
        "clean artifact must verify: {}",
        pass.stdout
    );
    assert!(pass.stdout.contains("\"verified\": true"));

    let mut tampered: serde_json::Value =
        serde_json::from_slice(&fs::read(&artifact_path).expect("artifact"))
            .expect("artifact json");
    let content_hash = tampered["kts"]["proof"]["content_hash"]
        .as_str()
        .expect("content hash");
    tampered["kts"]["proof"]["content_hash"] =
        serde_json::Value::String(format!("0{}", &content_hash[1..]));
    fs::write(
        &tampered_path,
        serde_json::to_vec_pretty(&tampered).expect("tampered json"),
    )
    .expect("write tampered");

    let fail = run_verifier(&verifier, &tampered_path, &public_key_path);
    assert!(!fail.status.success(), "tampered artifact must fail");
    assert!(fail.stdout.contains("\"verified\": false"));
}

fn start_aip(services_dir: &Path, tmp: &Path, port: u16, service_token: &str) -> ChildGuard {
    let aip_dir = services_dir.join("aip");
    let child = Command::new("cargo")
        .args(["run", "--quiet"])
        .current_dir(&aip_dir)
        .env("AIP_PORT", port.to_string())
        .env("AIP_SERVICE_TOKEN", service_token)
        .env("AIP_KEY_PATH", tmp.join("aip-signing.key"))
        .env("AIP_DELEGATION_LOG_PATH", tmp.join("aip-delegation.jsonl"))
        .env("AIP_REVOCATION_LOG_PATH", tmp.join("aip-revocation.jsonl"))
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("start aip");
    ChildGuard { child }
}

fn start_chrono(chrono_dir: &str, tmp: &Path, port: u16) -> ChildGuard {
    let child = Command::new("cargo")
        .args(["run", "--quiet"])
        .current_dir(chrono_dir)
        .env("CHRONO_PORT", port.to_string())
        .env("CHRONO_KEY_PATH", tmp.join("chrono-signing.key"))
        .env("CHRONO_LOG_DIR", tmp.join("chrono-log"))
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("start chrono");
    ChildGuard { child }
}

fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .expect("bind free port")
        .local_addr()
        .expect("local addr")
        .port()
}

fn wait_for_health(port: u16, service: &str) {
    let deadline = Instant::now() + Duration::from_secs(30);
    while Instant::now() < deadline {
        let status = Command::new("curl")
            .args(["-fsS", &format!("http://127.0.0.1:{port}/health")])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        if matches!(status, Ok(s) if s.success()) {
            return;
        }
        thread::sleep(Duration::from_millis(250));
    }
    panic!("{service} did not become healthy on port {port}");
}

fn curl_json(
    method: &str,
    url: &str,
    body: Option<serde_json::Value>,
    headers: &[(&str, &str)],
) -> serde_json::Value {
    let mut command = Command::new("curl");
    command.args(["-fsS", "-X", method, url]);
    for (name, value) in headers {
        command.args(["-H", &format!("{name}: {value}")]);
    }
    if let Some(body) = body {
        command.args([
            "-H",
            "Content-Type: application/json",
            "-d",
            &body.to_string(),
        ]);
    }
    let output = command.output().expect("curl");
    assert!(
        output.status.success(),
        "curl failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).expect("json response")
}

fn write_verifier_artifact(
    append: &serde_json::Value,
    artifact_path: &Path,
    public_key_path: &Path,
) {
    let content_hash = sha256_hex(b"demo.action");
    let decision_hash = sha256_hex(b"trusted-demo-decision");
    let trace_id = append["trace_id"].as_str().expect("trace_id");
    let timestamp = append["appended_at"].as_str().expect("appended_at");
    let chain_position = append["sequence"].as_u64().expect("sequence");
    let entry_hash = append["entry_hash"].as_str().expect("entry_hash");
    let proof_hash = sha256_hex(
        format!(
            "{content_hash}|{decision_hash}|{trace_id}|{timestamp}|{chain_position}|{entry_hash}"
        )
        .as_bytes(),
    );

    let signing_key = SigningKey::generate(&mut OsRng);
    let public_key_hex = hex::encode(signing_key.verifying_key().to_bytes());
    let payload = format!(
        "KTSv1|KTS/v1|{content_hash}|{decision_hash}|{proof_hash}|{trace_id}|{chain_position}"
    );
    let signature = STANDARD.encode(signing_key.sign(payload.as_bytes()).to_bytes());

    let artifact = json!({
        "kts": {
            "version": "KTS/v1",
            "proof": {
                "content_hash": content_hash,
                "decision_hash": decision_hash,
                "proof_hash": proof_hash,
                "signature": signature
            },
            "audit": {
                "trace_id": trace_id,
                "timestamp": timestamp,
                "chain_position": chain_position,
                "entry_hash": entry_hash
            }
        }
    });

    fs::write(
        artifact_path,
        serde_json::to_vec_pretty(&artifact).expect("artifact json"),
    )
    .expect("write artifact");
    fs::write(public_key_path, public_key_hex).expect("write public key");
}

fn run_verifier(verifier: &Path, artifact: &Path, public_key: &Path) -> VerifierOutput {
    let public_key_hex = fs::read_to_string(public_key).expect("public key");
    let output = Command::new("python3")
        .arg(verifier)
        .arg(artifact)
        .arg(public_key_hex)
        .output()
        .expect("run verifier");
    VerifierOutput {
        status: output.status,
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
    }
}

struct VerifierOutput {
    status: std::process::ExitStatus,
    stdout: String,
}

fn sha256_hex(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}
