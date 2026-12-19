//! Thin wrapper around the external `tailcat` CLI.
//!
//! Identity generation, the listener, and outgoing streams stay in the official
//! Go implementation. This adapter only owns the process lifecycle and parses
//! the small amount of output the desktop UI needs.

use std::{
    io::{BufRead, BufReader},
    path::Path,
    process::{Child, Command, Stdio},
    sync::mpsc,
    time::Duration,
};

use crate::adapters::online_store::LocalIdentity;

/// Ask Linux to terminate a child when this process exits, so a killed app
/// does not leave a tailcat server or client holding the same identity online.
#[cfg(target_os = "linux")]
fn die_with_parent(command: &mut Command) {
    use std::os::unix::process::CommandExt;

    const PR_SET_PDEATHSIG: i32 = 1;
    const SIGTERM: i32 = 15;
    unsafe extern "C" {
        fn prctl(option: i32, ...) -> i32;
    }
    // SAFETY: prctl(PR_SET_PDEATHSIG) is async-signal-safe and only affects
    // the forked child before exec.
    unsafe {
        command.pre_exec(move || {
            prctl(PR_SET_PDEATHSIG, SIGTERM);
            Ok(())
        });
    }
}

#[cfg(not(target_os = "linux"))]
fn die_with_parent(_command: &mut Command) {}

/// The virtual tailcat port used by the chess protocol.
pub const REMOTE_PORT: u16 = 39_876;

fn program() -> String {
    std::env::var("RUSTY_CASTLE_TAILCAT").unwrap_or_else(|_| "tailcat".to_owned())
}

/// Returns the installed tailcat version, if the CLI can be executed.
pub fn version() -> Option<String> {
    let output = Command::new(program()).arg("version").output().ok()?;
    if !output.status.success() {
        return None;
    }
    let version = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    (!version.is_empty()).then_some(version)
}

/// Generates a persistent server identity and its matching client key.
pub fn generate_identity(
    nickname: &str,
    server_key: &Path,
    client_key: &Path,
) -> Result<LocalIdentity, String> {
    if server_key.exists() || client_key.exists() {
        return Err("an identity key already exists".to_owned());
    }
    if let Some(parent) = server_key.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|error| format!("could not create identity directory: {error}"))?;
    }

    let server = Command::new(program())
        .args([
            "genkey",
            &format!("--key={}", server_key.display()),
            "--fixed-region",
        ])
        .output()
        .map_err(|error| format!("could not run tailcat: {error}"))?;
    if !server.status.success() {
        let message = String::from_utf8_lossy(&server.stderr).trim().to_owned();
        return Err(if message.is_empty() {
            "tailcat genkey failed".to_owned()
        } else {
            message
        });
    }
    let address = String::from_utf8_lossy(&server.stdout).trim().to_owned();
    if !address.starts_with("tc") || address.len() < 20 {
        let _ = std::fs::remove_file(server_key);
        return Err("tailcat returned an invalid address".to_owned());
    }

    let client = Command::new(program())
        .args([
            "genkey",
            "--client",
            &format!("--key={}", client_key.display()),
        ])
        .output()
        .map_err(|error| format!("could not run tailcat: {error}"))?;
    if !client.status.success() {
        let _ = std::fs::remove_file(server_key);
        return Err("tailcat could not generate the client key".to_owned());
    }
    let client_public = String::from_utf8_lossy(&client.stdout).trim().to_owned();
    if !client_public.starts_with("nodekey:") {
        let _ = std::fs::remove_file(server_key);
        let _ = std::fs::remove_file(client_key);
        return Err("tailcat returned an invalid client key".to_owned());
    }

    Ok(LocalIdentity {
        nickname: nickname.trim().to_owned(),
        address,
        client_public,
    })
}

/// Checks that a pasted address is accepted by the tailcat CLI.
pub fn validate_address(address: &str) -> Result<(), String> {
    let address = address.trim();
    if address.is_empty() {
        return Err("enter a tailcat address".to_owned());
    }
    let output = Command::new(program())
        .args(["parse", address])
        .output()
        .map_err(|error| format!("could not run tailcat: {error}"))?;
    if output.status.success() {
        Ok(())
    } else {
        let message = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        Err(if message.is_empty() {
            "not a valid tailcat address".to_owned()
        } else {
            message
        })
    }
}

/// A running `tailcat serve` process.
pub struct TailcatServer {
    child: Child,
}

impl TailcatServer {
    /// Starts a listener and waits until tailcat reports that it is ready.
    pub fn start(server_key: &Path, local_port: u16) -> Result<Self, String> {
        let mapping = format!("{REMOTE_PORT}:127.0.0.1:{local_port}");
        let mut command = Command::new(program());
        command
            .arg(format!("--key={}", server_key.display()))
            .arg("serve")
            .arg(mapping)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped());
        die_with_parent(&mut command);
        let mut child = command
            .spawn()
            .map_err(|error| format!("could not start tailcat: {error}"))?;
        let stderr = child
            .stderr
            .take()
            .ok_or_else(|| "tailcat stderr unavailable".to_owned())?;
        let (sender, receiver) = mpsc::channel();
        std::thread::spawn(move || {
            let mut reported = false;
            for line in BufReader::new(stderr).lines() {
                let Ok(line) = line else { break };
                if line.contains("Server listening") {
                    reported = true;
                    let _ = sender.send(Ok(()));
                } else if (line.contains("error") || line.contains("fatal")) && !reported {
                    let _ = sender.send(Err(line));
                }
            }
            if !reported {
                let _ = sender.send(Err("tailcat server exited before listening".to_owned()));
            }
        });
        match receiver.recv_timeout(Duration::from_secs(15)) {
            Ok(Ok(())) => Ok(Self { child }),
            Ok(Err(error)) => {
                let _ = child.kill();
                let _ = child.wait();
                Err(error)
            }
            Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                Err("tailcat server did not become ready".to_owned())
            }
        }
    }
}

impl Drop for TailcatServer {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Starts a tailcat client using stdin/stdout as the tunnel stream.
pub fn spawn_client(client_key: &Path, address: &str) -> Result<Child, String> {
    let mut command = Command::new(program());
    command
        .arg(format!("--key={}", client_key.display()))
        .arg(address)
        .arg(REMOTE_PORT.to_string())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    die_with_parent(&mut command);
    command
        .spawn()
        .map_err(|error| format!("could not start tailcat: {error}"))
}
