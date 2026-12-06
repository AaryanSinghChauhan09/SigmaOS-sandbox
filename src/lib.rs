//! SigmaOS sandbox manager.
//!
//! Profiles declare `allow_network` / `allow_filesystem` restrictions.
//! Execution goes through `bwrap` (bubblewrap) when available: network is
//! dropped with `--unshare-net`, and filesystem access is limited to a
//! read-only system tree plus a private tmpfs unless the profile allows it.
//! Without a sandbox backend, unrestricted profiles still run directly;
//! restricted profiles fail fast rather than silently running unsandboxed.

#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::fmt;

#[derive(Debug)]
pub enum SandboxError {
    InvalidProfile(String),
    UnknownProfile(String),
    NoBackend(String),
}

impl fmt::Display for SandboxError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidProfile(e) => write!(f, "invalid profile: {e}"),
            Self::UnknownProfile(e) => write!(f, "unknown profile: {e}"),
            Self::NoBackend(e) => write!(f, "no sandbox backend available: {e}"),
        }
    }
}
impl std::error::Error for SandboxError {}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct SandboxProfile {
    pub id: String,
    pub name: String,
    pub allow_network: bool,
    pub allow_filesystem: bool,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct SandboxConfig {
    pub profiles: BTreeMap<String, SandboxProfile>,
}

impl SandboxConfig {
    pub fn new() -> Self {
        Self {
            profiles: BTreeMap::new(),
        }
    }

    pub fn add_profile(&mut self, profile: SandboxProfile) -> Result<(), SandboxError> {
        if profile.name.is_empty() {
            return Err(SandboxError::InvalidProfile("name empty".into()));
        }
        self.profiles.insert(profile.id.clone(), profile);
        Ok(())
    }

    pub fn get(&self, id: &str) -> Option<&SandboxProfile> {
        self.profiles.get(id)
    }

    pub fn list_profiles(&self) -> Vec<&SandboxProfile> {
        self.profiles.values().collect()
    }

    /// Locate a sandbox launcher on PATH.
    /// Only `bwrap` is supported: its argv contract is what
    /// [`launch_argv`](Self::launch_argv) emits.
    pub fn find_backend() -> Option<&'static str> {
        std::process::Command::new("which")
            .arg("bwrap")
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
            .then_some("bwrap")
    }

    /// Build the argv used to launch `cmd` under `profile`.
    ///
    /// Returns `Ok(None)` when no restrictions apply and the command can
    /// run directly. Returns `Err(NoBackend)` when restrictions are
    /// required but no sandbox tool is installed.
    pub fn launch_argv(
        &self,
        profile_id: &str,
        cmd: &[String],
    ) -> Result<Option<Vec<String>>, SandboxError> {
        let profile = self
            .get(profile_id)
            .ok_or_else(|| SandboxError::UnknownProfile(profile_id.to_string()))?;
        if cmd.is_empty() {
            return Err(SandboxError::InvalidProfile("empty command".into()));
        }
        if profile.allow_network && profile.allow_filesystem {
            return Ok(None); // unrestricted → run directly
        }
        let backend = Self::find_backend()
            .ok_or_else(|| SandboxError::NoBackend("install bubblewrap".into()))?;
        let mut argv = vec![backend.to_string()];
        argv.push("--die-with-parent".into());
        argv.push("--new-session".into());
        if !profile.allow_network {
            argv.push("--unshare-net".into());
        }
        if !profile.allow_filesystem {
            // Minimal world: ro system dirs + private tmp + dev nodes.
            for d in ["/usr", "/bin", "/lib", "/lib64", "/etc"] {
                argv.push("--ro-bind".into());
                argv.push(d.into());
                argv.push(d.into());
            }
            argv.push("--tmpfs".into());
            argv.push("/tmp".into());
            argv.push("--tmpfs".into());
            argv.push("/home".into());
            argv.push("--dev".into());
            argv.push("/dev".into());
        } else {
            // Filesystem allowed: still drop network if required.
            argv.push("--bind".into());
            argv.push("/".into());
            argv.push("/".into());
        }
        argv.push("--".into());
        argv.extend(cmd.iter().cloned());
        Ok(Some(argv))
    }

    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(self)
    }

    pub fn from_json(s: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(s)
    }
}

impl Default for SandboxConfig {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn prof(id: &str, net: bool, fs: bool) -> SandboxProfile {
        SandboxProfile {
            id: id.into(),
            name: id.into(),
            allow_network: net,
            allow_filesystem: fs,
        }
    }

    #[test]
    fn test_add_profile() {
        // Arrange
        let mut cfg = SandboxConfig::new();
        // Act
        cfg.add_profile(prof("1", false, false)).unwrap();
        // Assert
        assert_eq!(cfg.list_profiles().len(), 1);
        assert!(cfg
            .add_profile(SandboxProfile {
                id: "2".into(),
                name: String::new(),
                allow_network: true,
                allow_filesystem: true,
            })
            .is_err());
    }

    #[test]
    fn test_unrestricted_runs_directly() {
        // Arrange
        let mut cfg = SandboxConfig::new();
        cfg.add_profile(prof("open", true, true)).unwrap();
        let cmd = vec!["echo".to_string(), "hi".to_string()];
        // Act
        let argv = cfg.launch_argv("open", &cmd).unwrap();
        // Assert
        assert!(argv.is_none());
    }

    #[test]
    fn test_unknown_profile_rejected() {
        // Arrange
        let cfg = SandboxConfig::new();
        // Act & Assert
        assert!(matches!(
            cfg.launch_argv("ghost", &["ls".into()]),
            Err(SandboxError::UnknownProfile(_))
        ));
    }

    #[test]
    fn test_restricted_requires_backend_or_fails() {
        // Arrange
        let mut cfg = SandboxConfig::new();
        cfg.add_profile(prof("locked", false, false)).unwrap();
        let cmd = vec!["ls".to_string()];
        // Act
        match cfg.launch_argv("locked", &cmd) {
            // Backend present → argv starts with it and contains restrictions
            Ok(Some(argv)) => {
                assert_eq!(argv[0], "bwrap");
                assert!(argv.iter().any(|a| a == "--unshare-net"));
            }
            // No backend → fail-fast, never silently unsandboxed
            Ok(None) => panic!("restricted profile must not run directly"),
            Err(SandboxError::NoBackend(_)) => {}
            Err(e) => panic!("unexpected error: {e}"),
        }
    }

    #[test]
    fn test_json_roundtrip() {
        // Arrange
        let mut cfg = SandboxConfig::new();
        cfg.add_profile(prof("p", true, false)).unwrap();
        // Act
        let back = SandboxConfig::from_json(&cfg.to_json().unwrap()).unwrap();
        // Assert
        assert!(back.get("p").is_some());
        assert!(!back.get("p").unwrap().allow_filesystem);
    }
}
