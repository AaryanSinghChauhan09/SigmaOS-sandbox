//! SigmaOS sandbox manager.

#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::fmt;

#[derive(Debug)]
pub enum SandboxError { InvalidProfile(String), }
impl fmt::Display for SandboxError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self { Self::InvalidProfile(e) => write!(f, "invalid profile: {e}"), }
    }
}
impl std::error::Error for SandboxError {}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct SandboxProfile { pub id: String, pub name: String, pub allow_network: bool, pub allow_filesystem: bool }

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct SandboxConfig { pub profiles: BTreeMap<String, SandboxProfile> }

impl SandboxConfig {
    pub fn new() -> Self { Self { profiles: BTreeMap::new() } }
    pub fn add_profile(&mut self, profile: SandboxProfile) -> Result<(), SandboxError> {
        if profile.name.is_empty() { return Err(SandboxError::InvalidProfile("name empty".into())); }
        self.profiles.insert(profile.id.clone(), profile);
        Ok(())
    }
    pub fn list_profiles(&self) -> Vec<&SandboxProfile> { self.profiles.values().collect() }
    pub fn to_json(&self) -> Result<String, serde_json::Error> { serde_json::to_string_pretty(self) }
    pub fn from_json(s: &str) -> Result<Self, serde_json::Error> { serde_json::from_str(s) }
}

#[cfg(test)]
mod tests { use super::*; #[test] fn test_add_profile() { let mut cfg = SandboxConfig::new(); cfg.add_profile(SandboxProfile { id: "1".to_string(), name: "restricted".to_string(), allow_network: false, allow_filesystem: false }).unwrap(); assert_eq!(cfg.list_profiles().len(), 1); } }
