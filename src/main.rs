use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn state_path() -> PathBuf {
    dirs::state_dir()
        .map(|p| p.join("sigmaos/sandbox.json"))
        .unwrap_or_else(|| PathBuf::from("/var/lib/sigmaos/sandbox.json"))
}

fn load() -> sigmaos_sandbox::SandboxConfig {
    let path = state_path();
    if path.exists() {
        fs::read_to_string(&path)
            .ok()
            .and_then(|s| sigmaos_sandbox::SandboxConfig::from_json(&s).ok())
            .unwrap_or_default()
    } else {
        sigmaos_sandbox::SandboxConfig::new()
    }
}

fn save(cfg: &sigmaos_sandbox::SandboxConfig) -> Result<(), Box<dyn std::error::Error>> {
    let path = state_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(&path, cfg.to_json()?)?;
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() {
        eprintln!("usage: sigmaos-sandbox <command>\ncommands: add list remove run path");
        return Ok(());
    }
    match args[0].as_str() {
        "add" => {
            if args.len() < 5 {
                return Err(
                    "usage: sigmaos-sandbox add <id> <name> <allow_network> <allow_filesystem>"
                        .into(),
                );
            }
            let mut cfg = load();
            cfg.add_profile(sigmaos_sandbox::SandboxProfile {
                id: args[1].clone(),
                name: args[2].clone(),
                allow_network: args[3] == "true",
                allow_filesystem: args[4] == "true",
            })?;
            save(&cfg)?;
            println!("profile '{}' added", args[1]);
        }
        "list" => {
            for profile in load().list_profiles() {
                println!(
                    "{}: {} (net:{}, fs:{})",
                    profile.id, profile.name, profile.allow_network, profile.allow_filesystem
                );
            }
        }
        "remove" => {
            if args.len() != 2 {
                return Err("usage: sigmaos-sandbox remove <id>".into());
            }
            let mut cfg = load();
            cfg.profiles.remove(&args[1]);
            save(&cfg)?;
            println!("profile '{}' removed", args[1]);
        }
        "run" => {
            if args.len() < 3 {
                return Err("usage: sigmaos-sandbox run <profile_id> <command...>".into());
            }
            let cfg = load();
            let cmd = &args[2..];
            match cfg.launch_argv(&args[1], cmd)? {
                // Unrestricted profile → exec directly.
                None => {
                    let status = Command::new(&cmd[0]).args(&cmd[1..]).status()?;
                    std::process::exit(status.code().unwrap_or(1));
                }
                Some(argv) => {
                    let status = Command::new(&argv[0]).args(&argv[1..]).status()?;
                    std::process::exit(status.code().unwrap_or(1));
                }
            }
        }
        "path" => println!("{}", state_path().display()),
        _ => return Err(format!("unknown command: {}", args[0]).into()),
    }
    Ok(())
}
