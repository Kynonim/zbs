use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{exit, Command};
use std::thread;
use std::time::Duration;

const VERSION: &str = "0.4.0";

// ANSI Color Codes
const RESET: &str = "\x1b[0m";
const BOLD: &str = "\x1b[1m";
const DIM: &str = "\x1b[90m";
const RED: &str = "\x1b[31m";
const GREEN: &str = "\x1b[32m";
const YELLOW: &str = "\x1b[33m";
const BLUE: &str = "\x1b[34m";
const CYAN: &str = "\x1b[36m";

#[derive(Clone, Debug)]
struct ServiceConfig {
  name: String,
  bin: String,
  args: Vec<String>,
  data_dir: String,
  log_path: String,
}

fn main() {
  let args: Vec<String> = env::args().collect();

  if args.len() < 2 {
    print_help();
    exit(1);
  }

  let home = env::var("HOME").unwrap_or_else(|_| {
    eprintln!("{RED}[ERROR]{RESET} Environment variable HOME tidak ditemukan.");
    exit(1);
  });
  let user = env::var("USER").unwrap_or_else(|_| "riky".to_string());

  let config_dir = PathBuf::from(&home).join(".config/zbs");
  let config_file = config_dir.join("services.conf");
  let plist_dir = PathBuf::from(&home).join("Library/LaunchAgents");
  let _ = fs::create_dir_all(&plist_dir);

  ensure_default_config(&config_file, &home, &user);
  let mut services = load_services(&config_file, &home, &user);

  let action = args[1].as_str();
  match action {
    "-h" | "--help" | "help" => {
      print_help();
      return;
    }
    "-v" | "--version" | "version" => {
      println!("zbs {VERSION}");
      return;
    }
    "add" => {
      cmd_add(&args[2..], &mut services, &config_file, &home, &user);
      return;
    }
    "remove" | "rm" | "delete" => {
      if args.len() < 3 {
        eprintln!("{RED}[ERROR]{RESET} Tentukan nama service yang akan dihapus.");
        exit(1);
      }
      cmd_remove(args[2].as_str(), &mut services, &config_file, &plist_dir);
      return;
    }
    "config" => {
      println!("{BOLD}{CYAN}Lokasi Konfigurasi:{RESET} {}", config_file.display());
      if let Ok(content) = fs::read_to_string(&config_file) {
        println!("\n{DIM}{content}{RESET}");
      }
      return;
    }
    "list" | "ls" | "status" => {
      list_services(&services, &plist_dir);
      return;
    }
    "info" => {
      let target = args.get(2).map(String::as_str).unwrap_or("all");
      let targets = resolve_targets(target, &services);
      for cfg in targets {
        show_info(&cfg, &plist_dir);
      }
      return;
    }
    "log" | "logs" => {
      if args.len() < 3 {
        eprintln!("{RED}[ERROR]{RESET} Tentukan nama service untuk melihat log.");
        exit(1);
      }
      let target = args[2].as_str();
      match services.get(target) {
        Some(cfg) => show_log(cfg),
        None => {
          eprintln!("{RED}[ERROR]{RESET} Service tidak dikenal: {BOLD}{target}{RESET}");
          exit(1);
        }
      }
      return;
    }
    "start" | "stop" | "restart" => {}
    _ => {
      eprintln!("{RED}[ERROR]{RESET} Perintah tidak dikenal: {BOLD}{action}{RESET}\n");
      print_help();
      exit(1);
    }
  }

  if args.len() < 3 {
    eprintln!("{RED}[ERROR]{RESET} Target service dibutuhkan untuk perintah {BOLD}{action}{RESET}.\n");
    print_help();
    exit(1);
  }

  let targets = resolve_targets(args[2].as_str(), &services);

  for cfg in targets {
    match action {
      "start" => start_service(&cfg, &plist_dir),
      "stop" => stop_service(&cfg.name, &plist_dir),
      "restart" => {
        stop_service(&cfg.name, &plist_dir);
        thread::sleep(Duration::from_secs(1));
        start_service(&cfg, &plist_dir);
      }
      _ => unreachable!(),
    }
  }
}

fn prompt(label: &str) -> String {
  print!("{CYAN}?{RESET} {BOLD}{label}{RESET}: ");
  let _ = io::stdout().flush();
  let mut input = String::new();
  let _ = io::stdin().read_line(&mut input);
  input.trim().to_string()
}

fn cmd_add(
  extra_args: &[String],
  services: &mut BTreeMap<String, ServiceConfig>,
  config_file: &Path,
  home: &str,
  user: &str,
) {
  // Mendukung 2 mode:
  // 1. One-liner: zbs add <nama> <bin> [args...] [--data-dir <path>]
  // 2. Interaktif: zbs add
  let (name, bin, raw_args, raw_data_dir) = if extra_args.is_empty() {
    println!("{BOLD}{CYAN}Tambah Service Baru{RESET}");
    let n = prompt("Nama service (misal: redis)");
    if n.is_empty() || n == "all" {
      eprintln!("{RED}[ERROR]{RESET} Nama service tidak valid.");
      exit(1);
    }
    let b = prompt("Nama binary atau full path (misal: redis-server)");
    if b.is_empty() {
      eprintln!("{RED}[ERROR]{RESET} Binary wajib diisi.");
      exit(1);
    }
    let a = prompt("Argumen tambahan (opsional, enter jika kosong)");
    let d = prompt("Data directory (opsional, enter jika kosong)");
    (n, b, a, d)
  } else if extra_args.len() >= 2 {
    let n = extra_args[0].clone();
    if n == "all" {
      eprintln!("{RED}[ERROR]{RESET} Nama service tidak boleh 'all'.");
      exit(1);
    }
    let b = extra_args[1].clone();
    let mut arg_list = Vec::new();
    let mut d_dir = String::new();

    let mut i = 2;
    while i < extra_args.len() {
      if extra_args[i] == "--data-dir" && i + 1 < extra_args.len() {
        d_dir = extra_args[i + 1].clone();
        i += 2;
      } else {
        arg_list.push(extra_args[i].clone());
        i += 1;
      }
    }
    (n, b, arg_list.join(" "), d_dir)
  } else {
    eprintln!("{RED}[ERROR]{RESET} Format: zbs add <nama> <bin> [args...] [--data-dir <path>]");
    exit(1);
  };

  if find_bin(&bin).is_none() {
    println!("{YELLOW}[WARN]{RESET}  Binary {BOLD}{bin}{RESET} belum ditemukan di PATH saat ini, tetap menyimpan konfigurasi.");
  }

  let expanded_args: Vec<String> = raw_args
    .replace("{HOME}", home)
    .replace("{USER}", user)
    .split_whitespace()
    .map(String::from)
    .collect();

  let expanded_data_dir = raw_data_dir
    .replace("{HOME}", home)
    .replace("{USER}", user);

  let is_update = services.contains_key(&name);

  services.insert(
    name.clone(),
    ServiceConfig {
      name: name.clone(),
      bin,
      args: expanded_args,
      data_dir: expanded_data_dir,
      log_path: format!("/tmp/zerobrew-{name}.err.log"),
    },
  );

  save_services(config_file, services, home, user);

  if is_update {
    println!("{GREEN}[UPDATED]{RESET} Service {BOLD}{name}{RESET} diperbarui.");
  } else {
    println!("{GREEN}[ADDED]{RESET}   Service {BOLD}{name}{RESET} ditambahkan. Jalankan dengan: {CYAN}zbs start {name}{RESET}");
  }
}

fn cmd_remove(
  target: &str,
  services: &mut BTreeMap<String, ServiceConfig>,
  config_file: &Path,
  plist_dir: &Path,
) {
  if !services.contains_key(target) {
    eprintln!("{RED}[ERROR]{RESET} Service {BOLD}{target}{RESET} tidak ditemukan.");
    exit(1);
  }

  // Hentikan dulu jika sedang berjalan
  let plist_path = plist_dir.join(format!("local.zerobrew.{target}.plist"));
  if plist_path.exists() {
    stop_service(target, plist_dir);
  }

  services.remove(target);
  let home = env::var("HOME").unwrap_or_default();
  let user = env::var("USER").unwrap_or_default();
  save_services(config_file, services, &home, &user);

  println!("{RED}[REMOVED]{RESET} Service {BOLD}{target}{RESET} dihapus dari konfigurasi.");
}

fn save_services(
  config_file: &Path,
  services: &BTreeMap<String, ServiceConfig>,
  home: &str,
  user: &str,
) {
  let mut out = String::from("# Konfigurasi Service Zerobrew (zbs)\n\n");
  for cfg in services.values() {
    out.push_str(&format!("[{}]\n", cfg.name));
    out.push_str(&format!("bin = {}\n", cfg.bin));
    if !cfg.args.is_empty() {
      let compact_args = cfg
        .args
        .join(" ")
        .replace(home, "{HOME}")
        .replace(user, "{USER}");
      out.push_str(&format!("args = {compact_args}\n"));
    }
    if !cfg.data_dir.is_empty() {
      let compact_dir = cfg.data_dir.replace(home, "{HOME}");
      out.push_str(&format!("data_dir = {compact_dir}\n"));
    }
    out.push('\n');
  }
  if let Err(e) = fs::write(config_file, out) {
    eprintln!("{RED}[ERROR]{RESET} Gagal menyimpan konfigurasi: {e}");
    exit(1);
  }
}

fn ensure_default_config(config_file: &Path, home: &str, user: &str) {
  if config_file.exists() {
    return;
  }
  if let Some(parent) = config_file.parent() {
    let _ = fs::create_dir_all(parent);
  }
  let default_content = format!(
r#"# Konfigurasi Service Zerobrew (zbs)

[mysql]
bin = mysqld_safe
args = --datadir=/opt/zerobrew/var/mysql
data_dir = /opt/zerobrew/var/mysql

[postgres]
bin = postgres
args = -D /opt/zerobrew/var/postgres
data_dir = /opt/zerobrew/var/postgres

[surrealdb]
bin = surreal
args = start --bind 127.0.0.1:2026 --user {user} --pass {user} surrealkv://{home}/Documents/SurrealDB
data_dir = {home}/Documents/SurrealDB
"#);
  let _ = fs::write(config_file, default_content);
}

fn load_services(config_file: &Path, home: &str, user: &str) -> BTreeMap<String, ServiceConfig> {
  let mut map = BTreeMap::new();
  let content = fs::read_to_string(config_file).unwrap_or_default();

  let mut current_name = String::new();
  let mut bin = String::new();
  let mut args = Vec::new();
  let mut data_dir = String::new();

  for raw_line in content.lines() {
    let line = raw_line.trim();
    if line.is_empty() || line.starts_with('#') {
      continue;
    }
    if line.starts_with('[') && line.ends_with(']') {
      if !current_name.is_empty() && !bin.is_empty() {
        map.insert(
          current_name.clone(),
          ServiceConfig {
            name: current_name.clone(),
            bin: bin.clone(),
            args: args.clone(),
            data_dir: data_dir.clone(),
            log_path: format!("/tmp/zerobrew-{current_name}.err.log"),
          },
        );
      }
      current_name = line[1..line.len() - 1].trim().to_string();
      bin.clear();
      args.clear();
      data_dir.clear();
    } else if let Some((k, v)) = line.split_once('=') {
      let key = k.trim();
      let val = v.trim().replace("{HOME}", home).replace("{USER}", user);
      match key {
        "bin" => bin = val,
        "args" => {
          args = val.split_whitespace().map(|s| s.to_string()).collect();
        }
        "data_dir" => data_dir = val,
        _ => {}
      }
    }
  }

  if !current_name.is_empty() && !bin.is_empty() {
    map.insert(
      current_name.clone(),
      ServiceConfig {
        name: current_name.clone(),
        bin,
        args,
        data_dir,
        log_path: format!("/tmp/zerobrew-{current_name}.err.log"),
      },
    );
  }
  map
}

fn print_help() {
  println!("{BOLD}{CYAN}zbs{RESET} {DIM}v{VERSION}{RESET} - Zerobrew Service Manager untuk macOS launchd\n");
  println!("{BOLD}PENGGUNAAN:{RESET}");
  println!("  zbs <PERINTAH> [ARGUMEN]\n");
  println!("{BOLD}PERINTAH:{RESET}");
  println!("  {GREEN}start{RESET} <service|all>      Menjalankan service & auto-start saat login");
  println!("  {RED}stop{RESET} <service|all>       Menghentikan service & menghapus auto-start");
  println!("  {YELLOW}restart{RESET} <service|all>    Memulai ulang service yang berjalan");
  println!("  {CYAN}add{RESET} [nama] [bin] [args]  Menambah/memperbarui service (interaktif / langsung)");
  println!("  {RED}remove{RESET} <service>         Menghentikan dan menghapus service dari daftar");
  println!("  {BLUE}list{RESET}                     Menampilkan status aktif, PID, dan plist");
  println!("  {BLUE}info{RESET} [service]           Menampilkan detail binary, data dir, dan log");
  println!("  {BLUE}log{RESET} <service>            Menampilkan 25 baris terakhir log error service");
  println!("  {BLUE}config{RESET}                   Menampilkan lokasi dan isi file services.conf");
  println!("  {CYAN}-h, --help{RESET}               Menampilkan bantuan ini");
  println!("  {CYAN}-v, --version{RESET}            Menampilkan versi aplikasi\n");
  println!("{BOLD}CONTOH MENAMBAH SERVICE:{RESET}");
  println!("  zbs add                                                     {DIM}# Mode interaktif{RESET}");
  println!("  zbs add redis redis-server --port 6379 --data-dir /opt/zerobrew/var/redis");
  println!("  zbs remove redis");
}

fn resolve_targets(
  target: &str,
  services: &BTreeMap<String, ServiceConfig>,
) -> Vec<ServiceConfig> {
  if target == "all" {
    services.values().cloned().collect()
  } else if let Some(cfg) = services.get(target) {
    vec![cfg.clone()]
  } else {
    let available: Vec<&str> = services.keys().map(String::as_str).collect();
    eprintln!("{RED}[ERROR]{RESET} Service tidak dikenal: {BOLD}{target}{RESET}. Tersedia: {}, all", available.join(", "));
    exit(1);
  }
}

fn find_bin(name: &str) -> Option<String> {
  if name.starts_with('/') && Path::new(name).exists() {
    return Some(name.to_string());
  }
  let candidates = [
    format!("/opt/zerobrew/prefix/bin/{name}"),
    format!("/opt/zerobrew/bin/{name}"),
    format!("/opt/homebrew/bin/{name}"),
    format!("/usr/local/bin/{name}"),
  ];
  for path in candidates {
    if Path::new(&path).exists() {
      return Some(path);
    }
  }
  if let Ok(output) = Command::new("which").arg(name).output() {
    let found = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if !found.is_empty() {
      return Some(found);
    }
  }
  None
}

fn generate_plist(cfg: &ServiceConfig, bin_path: &str) -> String {
  let label = format!("local.zerobrew.{}", cfg.name);
  let out_log = format!("/tmp/zerobrew-{}.out.log", cfg.name);

  let mut prog_args = format!("        <string>{bin_path}</string>\n");
  for arg in &cfg.args {
    prog_args.push_str(&format!("        <string>{arg}</string>\n"));
  }

  format!(
r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key><string>{label}</string>
  <key>ProgramArguments</key>
  <array>
{prog_args}    </array>
  <key>RunAtLoad</key><true/>
  <key>KeepAlive</key><true/>
  <key>StandardOutPath</key><string>{out_log}</string>
  <key>StandardErrorPath</key><string>{}</string>
</dict>
</plist>"#, cfg.log_path)
}

fn start_service(cfg: &ServiceConfig, plist_dir: &Path) {
  let bin_path = match find_bin(&cfg.bin) {
    Some(path) => path,
    None => {
      eprintln!("{RED}[ERROR]{RESET} Binary {BOLD}{}{RESET} untuk {} tidak ditemukan.", cfg.bin, cfg.name);
      return;
    }
  };

  if !cfg.data_dir.is_empty() && !Path::new(&cfg.data_dir).exists() {
    println!("{YELLOW}[WARN]{RESET}  Direktori data {DIM}{}{RESET} belum ada.", cfg.data_dir);
  }

  let plist_path = plist_dir.join(format!("local.zerobrew.{}.plist", cfg.name));
  let content = generate_plist(cfg, &bin_path);

  if let Err(e) = fs::write(&plist_path, content) {
    eprintln!("{RED}[ERROR]{RESET} Gagal menulis plist untuk {}: {e}", cfg.name);
    return;
  }

  let _ = Command::new("launchctl")
    .args(["unload", "-w"])
    .arg(&plist_path)
    .output();

  match Command::new("launchctl")
    .args(["load", "-w"])
    .arg(&plist_path)
    .status()
  {
    Ok(status) if status.success() => {
      println!("{GREEN}[STARTED]{RESET} {BOLD}{}{RESET}", cfg.name);
    }
    _ => {
      eprintln!("{RED}[FAILED]{RESET}  Gagal menjalankan {BOLD}{}{RESET}", cfg.name);
    }
  }
}

fn stop_service(name: &str, plist_dir: &Path) {
  let plist_path = plist_dir.join(format!("local.zerobrew.{name}.plist"));
  if plist_path.exists() {
    let _ = Command::new("launchctl")
      .args(["unload", "-w"])
      .arg(&plist_path)
      .output();
    let _ = fs::remove_file(&plist_path);
    println!("{RED}[STOPPED]{RESET} {BOLD}{name}{RESET}");
  } else {
    println!("{DIM}[INFO]{RESET}    {name} tidak dalam status aktif");
  }
}

fn get_service_pid(label: &str) -> Option<String> {
  let output = Command::new("launchctl").arg("list").output().ok()?;
  let stdout = String::from_utf8_lossy(&output.stdout);
  for line in stdout.lines() {
    if line.ends_with(label) {
      let parts: Vec<&str> = line.split_whitespace().collect();
      if let Some(&pid) = parts.first() {
        if pid != "-" {
            return Some(pid.to_string());
        }
      }
    }
  }
  None
}

fn list_services(services: &BTreeMap<String, ServiceConfig>, plist_dir: &Path) {
  println!("{BOLD}{:<14} {:<12} {:<8} {}{RESET}", "SERVICE", "STATUS", "PID", "PLIST");
  for name in services.keys() {
    let label = format!("local.zerobrew.{name}");
    let plist_path = plist_dir.join(format!("{label}.plist"));
    let pid = get_service_pid(&label);

    if plist_path.exists() {
      match pid {
        Some(p) => println!(
          "{:<14} {GREEN}{:<12}{RESET} {:<8} {DIM}{}{RESET}",
          name,
          "running",
          p,
          plist_path.display()
        ),
        None => println!(
          "{:<14} {YELLOW}{:<12}{RESET} {:<8} {DIM}{}{RESET}",
          name,
          "loaded/err",
          "-",
          plist_path.display()
        ),
      }
    } else {
      println!("{:<14} {DIM}{:<12} {:<8} -{RESET}", name, "stopped", "-");
    }
  }
}

fn show_info(cfg: &ServiceConfig, plist_dir: &Path) {
  let bin = find_bin(&cfg.bin).unwrap_or_else(|| "tidak ditemukan".to_string());
  let plist_path = plist_dir.join(format!("local.zerobrew.{}.plist", cfg.name));

  println!("{BOLD}{CYAN}[{}]{RESET}", cfg.name);
  println!("  Binary   : {bin}");
  if !cfg.args.is_empty() {
    println!("  Args     : {}", cfg.args.join(" "));
  }
  if !cfg.data_dir.is_empty() {
    println!("  Data Dir : {}", cfg.data_dir);
  }
  println!("  Err Log  : {}", cfg.log_path);
  println!(
    "  Plist    : {}",
    if plist_path.exists() {
      plist_path.display().to_string()
    } else {
      format!("{DIM}belum dibuat{RESET}")
    }
  );
}

fn show_log(cfg: &ServiceConfig) {
  println!("{BOLD}{CYAN}==> Log {} ({}) <=={RESET}", cfg.name, cfg.log_path);
  if !Path::new(&cfg.log_path).exists() {
    println!("{DIM}File log belum tersedia.{RESET}");
    return;
  }
  let _ = Command::new("tail")
    .args(["-n", "25", &cfg.log_path])
    .status();
}
