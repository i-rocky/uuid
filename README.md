# uuidgen

`uuidgen` for Windows in Rust with Linux/macOS-compatible command-line behavior.

## Supported flags

- `-r`, `--random`: generate random-based UUID (v4)
- `-t`, `--time`: generate time-based UUID (v1)
- `-n`, `--namespace <ns>`: namespace for hash-based UUID generation
  - aliases: `@dns`, `@url`, `@oid`, `@x500`
- `-N`, `--name <name>`: name for hash-based UUID generation
- `-m`, `--md5`: generate UUID v3 (MD5)
- `-s`, `--sha1`: generate UUID v5 (SHA1)
- `-x`, `--hex`: interpret `--name` as a hex string
- `-hdr`: emit C header-style UUID bytes (macOS compatibility)
- `-h`, `--help`: help output
- `-V`, `--version`: version output

## Parity notes

- Linux mode precedence is preserved: the last mode flag (`-r`, `-t`, `-m`, `-s`) wins.
- Linux hash-mode validation rules are preserved (`--namespace`/`--name` requirements).
- macOS `-hdr` style output is supported as an extra compatibility flag.

## Usage

```sh
uuidgen
uuidgen -t
uuidgen -n @dns -N example.com -s
uuidgen -n @dns -N 666f6f -x -m
uuidgen -hdr
```

## Install

### Windows (Scoop)

```powershell
scoop bucket add rocky https://github.com/i-rocky/scoop-bucket
scoop install uuidgen
```

### Manual (GitHub Releases)

Download the archive for your platform from:

`https://github.com/i-rocky/uuid/releases/latest`

Then place `uuidgen` (`uuidgen.exe` on Windows) on your `PATH`.

## Build

```sh
cargo build --release
```

## Test

```sh
cargo test
```

## Release assets

Tagging `v*` publishes:

- `uuid-windows-x86_64-vX.Y.Z.zip`
- `uuid-linux-x86_64-vX.Y.Z.tar.gz`
- `uuid-linux-aarch64-vX.Y.Z.tar.gz`
- `uuid-darwin-x86_64-vX.Y.Z.tar.gz`
- `uuid-darwin-aarch64-vX.Y.Z.tar.gz`
- `SHA256SUMS.txt`
