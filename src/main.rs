//! sigmaos-xorg — X display server output configuration CLI
#![forbid(unsafe_code)]
//! Backed by `sigmaos_xorg_server::DisplayManager`.
//! Persists to `$XDG_STATE_HOME/sigmaos/displays.json`.

use sigmaos_xorg_server::{DisplayManager, DisplayOutput, VideoMode};
use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::exit;

fn state_path() -> PathBuf {
    let base = env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            let mut p = env::var_os("HOME")
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("/tmp"));
            p.push(".local/state");
            p
        });
    base.join("sigmaos/displays.json")
}

fn load() -> DisplayManager {
    let path = state_path();
    if path.exists() {
        if let Ok(text) = fs::read_to_string(&path) {
            if let Ok(d) = DisplayManager::from_json(&text) {
                return d;
            }
        }
    }
    DisplayManager::new()
}

fn save(d: &DisplayManager) -> Result<(), String> {
    let path = state_path();
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    }
    fs::write(&path, d.to_json().map_err(|e| e.to_string())?)
        .map_err(|e| format!("cannot write {}: {e}", path.display()))
}

fn usage() -> ! {
    eprintln!("usage: sigmaos-xorg <command> [args]");
    eprintln!("commands:");
    eprintln!("  add <output> <mode> [--pos <x>,<y>] [--primary] [--disable]");
    eprintln!("  remove <output>");
    eprintln!("  list");
    eprintln!("  get <output>");
    eprintln!("  mode <output> <mode>");
    eprintln!("  pos <output> <x>,<y>");
    eprintln!("  primary <output>");
    eprintln!("  enable <output> | disable <output>");
    eprintln!("  bounds                   desktop bounding box");
    eprintln!("  path");
    exit(2);
}

fn parse_mode(s: &str) -> Result<VideoMode, String> {
    VideoMode::parse(s).map_err(|e| e.to_string())
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() {
        usage();
    }
    let result: Result<(), String> = (|| {
        match args[0].as_str() {
            "add" => {
                if args.len() < 3 {
                    return Err("usage: sigmaos-xorg add <output> <mode> [options]".into());
                }
                let mode = parse_mode(&args[2])?;
                let mut out = DisplayOutput::new(&args[1], mode).map_err(|e| e.to_string())?;
                let mut i = 3;
                while i < args.len() {
                    match args[i].as_str() {
                        "--pos" if i + 1 < args.len() => {
                            let (x, y) =
                                args[i + 1].split_once(',').ok_or("--pos needs <x>,<y>")?;
                            out.x = x.parse().map_err(|_| "bad x".to_string())?;
                            out.y = y.parse().map_err(|_| "bad y".to_string())?;
                            i += 2;
                        }
                        "--primary" => {
                            out.primary = true;
                            i += 1;
                        }
                        "--disable" => {
                            out.enabled = false;
                            i += 1;
                        }
                        other => return Err(format!("unknown flag: {other}")),
                    }
                }
                let mut d = load();
                d.add(out).map_err(|e| e.to_string())?;
                if d.get(&args[1]).map_err(|e| e.to_string())?.primary {
                    // re-run set_primary to clear others
                    d.set_primary(&args[1]).map_err(|e| e.to_string())?;
                }
                save(&d)?;
                println!("output '{}' added", args[1]);
            }
            "remove" => {
                if args.len() != 2 {
                    return Err("usage: sigmaos-xorg remove <output>".into());
                }
                let mut d = load();
                d.remove(&args[1]).map_err(|e| e.to_string())?;
                save(&d)?;
                println!("output '{}' removed", args[1]);
            }
            "list" => {
                let d = load();
                for n in d.names() {
                    let o = d.get(n).map_err(|e| e.to_string())?;
                    println!(
                        "{} {} {} @{},{}{}{}",
                        n,
                        o.mode.to_string(),
                        if o.enabled { "on" } else { "off" },
                        o.x,
                        o.y,
                        if o.primary { " [primary]" } else { "" },
                        if o.enabled { "" } else { "" }
                    );
                }
                if d.names().is_empty() {
                    println!("(no outputs)");
                }
            }
            "get" => {
                if args.len() != 2 {
                    return Err("usage: sigmaos-xorg get <output>".into());
                }
                let o = load().get(&args[1]).map_err(|e| e.to_string())?.clone();
                println!("name: {}", o.name);
                println!("mode: {}", o.mode.to_string());
                println!("position: {},{}", o.x, o.y);
                println!("primary: {}", o.primary);
                println!("enabled: {}", o.enabled);
            }
            "mode" => {
                if args.len() != 3 {
                    return Err("usage: sigmaos-xorg mode <output> <mode>".into());
                }
                let mut d = load();
                d.get_mut(&args[1]).map_err(|e| e.to_string())?.mode = parse_mode(&args[2])?;
                save(&d)?;
                println!("'{}' mode -> {}", args[1], args[2]);
            }
            "pos" => {
                if args.len() != 3 {
                    return Err("usage: sigmaos-xorg pos <output> <x>,<y>".into());
                }
                let (x, y) = args[2].split_once(',').ok_or("needs <x>,<y>")?;
                let mut d = load();
                {
                    let o = d.get_mut(&args[1]).map_err(|e| e.to_string())?;
                    o.x = x.parse().map_err(|_| "bad x".to_string())?;
                    o.y = y.parse().map_err(|_| "bad y".to_string())?;
                }
                let (nx, ny) = (
                    d.get(&args[1]).map_err(|e| e.to_string())?.x,
                    d.get(&args[1]).map_err(|e| e.to_string())?.y,
                );
                save(&d)?;
                println!("'{}' pos -> {},{}", args[1], nx, ny);
            }
            "primary" => {
                if args.len() != 2 {
                    return Err("usage: sigmaos-xorg primary <output>".into());
                }
                let mut d = load();
                d.set_primary(&args[1]).map_err(|e| e.to_string())?;
                save(&d)?;
                println!("'{}' is now primary", args[1]);
            }
            "enable" | "disable" => {
                if args.len() != 2 {
                    return Err(format!("usage: sigmaos-xorg {} <output>", args[0]));
                }
                let mut d = load();
                d.get_mut(&args[1]).map_err(|e| e.to_string())?.enabled = args[0] == "enable";
                save(&d)?;
                println!("'{}' {}abled", args[1], args[0]);
            }
            "bounds" => match load().desktop_bounds() {
                Some((x, y, w, h)) => println!("{x},{y} {w}x{h}"),
                None => println!("(no enabled outputs)"),
            },
            "path" => println!("{}", state_path().display()),
            other => return Err(format!("unknown command: {other}")),
        }
        Ok(())
    })();
    match result {
        Ok(()) => {}
        Err(e) => {
            eprintln!("sigmaos-xorg: {e}");
            if e.starts_with("unknown command") {
                usage();
            }
            exit(1);
        }
    }
}
