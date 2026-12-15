use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;

pub fn service_is_running(service: &str) -> bool {
    Command::new("/sbin/status")
        .arg(service)
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).contains("running"))
        .unwrap_or(false)
}

pub fn stop_service_checked(service: &str) -> io::Result<()> {
    let status = Command::new("/sbin/stop").arg(service).status()?;
    if status.success() {
        Ok(())
    } else {
        Err(io::Error::new(io::ErrorKind::Other, format!("failed to stop {service}")))
    }
}

pub struct FrameworkGuard {
    services: Vec<String>,
    run_dir: PathBuf,
}

impl FrameworkGuard {
    pub fn pause_kindle(dry_run: bool, run_dir: PathBuf) -> io::Result<Self> {
        fs::create_dir_all(&run_dir)?;
        let marker = run_dir.join("paused_services");
        fs::write(&marker, b"")?;
        let mut stopped = Vec::new();
        for service in ["kppmainapp", "lab126_gui", "framework"] {
            if dry_run || !service_is_running(service) {
                continue;
            }
            if let Err(error) = stop_service_checked(service) {
                for prior in stopped.iter().rev() {
                    let _ = Command::new("/sbin/start").arg(prior).status();
                }
                let _ = fs::remove_file(&marker);
                return Err(error);
            }
            stopped.push(service.to_string());
            fs::write(&marker, stopped.join("\n"))?;
        }
        Ok(Self { services: stopped, run_dir })
    }
}

impl Drop for FrameworkGuard {
    fn drop(&mut self) {
        for service in self.services.iter().rev() {
            let _ = Command::new("/sbin/start").arg(service).status();
        }
        let _ = fs::remove_file(self.run_dir.join("paused_services"));
        let _ = fs::remove_file(self.run_dir.join("vmini-ui"));
    }
}

pub fn spawn_recovery_watchdog(lifeline_pid: u32, run_dir: &Path) -> io::Result<()> {
    let script = r#"while kill -0 $1 2>/dev/null; do sleep 2; done; if [ -f "$2/paused_services" ]; then rev=""; for s in $(cat "$2/paused_services"); do rev="$s $rev"; done; for s in $rev; do /sbin/start "$s" >/dev/null 2>&1 || start "$s" >/dev/null 2>&1 || true; sleep 1; done; rm -f "$2/paused_services"; fi"#;
    Command::new("/bin/sh")
        .args(["-c", script, "_", &lifeline_pid.to_string(), run_dir.to_string_lossy().as_ref()])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
}

pub fn copy_to_tmpfs(source: &Path, destination: &Path) -> io::Result<()> {
    let temporary = destination.with_extension("tmp");
    fs::copy(source, &temporary)?;
    fs::rename(&temporary, destination)?;
    #[cfg(unix)]
    fs::set_permissions(destination, fs::Permissions::from_mode(0o755))?;
    std::env::set_current_dir("/")?;
    Ok(())
}

fn main() -> io::Result<()> {
    let mut ui_args = Vec::new();
    let mut dry_run = false;
    for arg in std::env::args().skip(1) {
        if arg == "--dry-run" {
            dry_run = true;
        } else {
            ui_args.push(arg);
        }
    }
    let run_dir = PathBuf::from("/dev/shm/vmini2");
    if dry_run {
        let _guard = FrameworkGuard::pause_kindle(true, run_dir)?;
        println!("lifeline: dry-run ok");
        return Ok(());
    }
    fs::create_dir_all(&run_dir)?;
        let ui_dst = run_dir.join("vmini-ui");
        let ui_src = [
            "/mnt/base-us/vmini2/current/vmini-ui",
            "/mnt/us/vmini2/current/vmini-ui",
            "/mnt/base-us/vmini2/bin/vmini-ui",
            "/mnt/us/vmini2/bin/vmini-ui",
        ]
        .iter()
        .map(Path::new)
        .find(|p| p.exists())
        .unwrap_or_else(|| Path::new("/mnt/base-us/vmini2/current/vmini-ui"));
        copy_to_tmpfs(ui_src, &ui_dst)?;
    let _guard = FrameworkGuard::pause_kindle(false, run_dir.clone())?;
    let _ = spawn_recovery_watchdog(std::process::id(), &run_dir);
    let status = Command::new(&ui_dst).args(&ui_args).current_dir("/").status()?;
    if !status.success() {
        let _ = fs::write(run_dir.join("lifeline.log"), format!("vmini-ui exited: {status}\n"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dry_run_guard_restores_and_cleans_marker() {
        let dir = std::env::temp_dir().join(format!("vmini-test-{}", std::process::id()));
        let marker = dir.join("paused_services");
        let guard = FrameworkGuard::pause_kindle(true, dir.clone()).unwrap();
        assert!(marker.exists());
        drop(guard);
        assert!(!marker.exists());
        assert!(!dir.join("vmini-ui").exists());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn copy_to_tmpfs_atomic_works() {
        let dir = std::env::temp_dir().join(format!("vmini-copy-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let source = dir.join("source");
        let destination = dir.join("destination");
        fs::write(&source, b"lifeline").unwrap();
        copy_to_tmpfs(&source, &destination).unwrap();
        assert_eq!(fs::read(&destination).unwrap(), b"lifeline");
        let _ = fs::remove_dir_all(dir);
    }
}
