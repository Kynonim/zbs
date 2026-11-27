# zbs (Zerobrew Services)

A fast, zero-dependency CLI service manager written in Rust to manage background daemons on macOS via `launchd` for binaries installed through [Zerobrew](https://github.com/lucasgelfond/zerobrew) (or any local binary).

Because Zerobrew focuses purely on ultra-fast package installation without a built-in `brew services` wrapper, `zbs` bridges that gap by automatically generating, loading, and cleaning up `~/Library/LaunchAgents/*.plist` files.

## Features

- **Zero External Dependencies:** Built purely with the Rust standard library (`std`). Compiles in under a second into a tiny native binary.
- **Familiar Workflow:** Drop-in replacement feel for `brew services` (`start`, `stop`, `restart`, `list`).
- **Dynamic Configuration:** Add or remove new services directly from the CLI (`zbs add` / `zbs remove`) or by editing `~/.config/zbs/services.conf` without recompiling.
- **Live PID & Log Inspection:** Check real `launchctl` process IDs, binary paths, and tail error logs with a single command.

## Installation

### Via Cargo (crates.io)

```bash
cargo install zbs
```

### Via Homebrew Tap

```bash
brew tap kynonim/tap
brew install zbs
```

### From Source

```bash
git clone https://github.com/Kynonim/zbs.git
cd zbs
cargo build --release
sudo cp target/release/zbs /usr/local/bin/zbs
```

## Usage

```bash
zbs <COMMAND> [SERVICE|all]
```

### Commands

| Command | Description |
| :--- | :--- |
| `start <service\|all>` | Start a service and enable auto-start on login (`RunAtLoad`) |
| `stop <service\|all>` | Stop a running service and remove its `.plist` file |
| `restart <service\|all>` | Restart a service |
| `add [name] [bin] [args]` | Register a new service (interactive mode if no arguments are passed) |
| `remove <service>` | Stop and remove a service from configuration |
| `list` | Show status (`running`, `loaded/err`, `stopped`), active PID, and plist path |
| `info [service]` | Show resolved binary path, arguments, data directory, and log path |
| `log <service>` | Show the last 25 lines of the service error log |
| `config` | Print the path and contents of `~/.config/zbs/services.conf` |
| `-h, --help` | Print help message |
| `-v, --version` | Print version |

### Examples

```bash
# Check status of all configured services
zbs list

# Start MySQL or SurrealDB
zbs start mysql
zbs start surrealdb

# Start or stop all configured services at once
zbs start all
zbs stop all

# Add a new service interactively
zbs add

# Add a new service in one line
zbs add redis redis-server --port 6379 --data-dir /opt/zerobrew/var/redis

# View error logs
zbs log mysql

# Remove a service
zbs remove redis
```

## Configuration

On first run, `zbs` automatically generates `~/.config/zbs/services.conf` with default entries for `mysql`, `postgres`, and `surrealdb`. You can customize or extend it anytime:

```ini
# ~/.config/zbs/services.conf
# Supported placeholders: {HOME}, {USER}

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
args = start --bind 127.0.0.1:2026 --user {USER} --pass {USER} surrealkv://{HOME}/Documents/SurrealDB
data_dir = {HOME}/Documents/SurrealDB
```

## License

MIT
