# Package & Plugin System

## Package Layout

```text
my-pkg/
├── package.json
└── src/
    └── main.mkti
```

`package.json`:

```json
{
  "name": "my-pkg",
  "version": "1.0.0",
  "description": "Reusable MukutistSh package",
  "author": "Mukutist",
  "license": "MIT",
  "main": "src/main.mkti",
  "dependencies": {},
  "runtime": { "python": true }
}
```

## Storage Locations

- Linux / Termux / macOS: `~/.local/share/mukutistsh/packages` (or `$XDG_DATA_HOME/mukutistsh/packages`)
- Windows: `%LOCALAPPDATA%\MukutistSh\packages`
- Override anywhere with `MUKTI_HOME=/custom/dir`

## Commands

```bash
mksh add ./my-pkg
mksh add ./release.zip
mksh add github:owner/repo
mksh install
mksh update [name]
mksh list [--global]
mksh search <query>
mksh info <name>
mksh remove <name>

# Run an installed package as a CLI plugin
mksh plugin list
mksh plugin run <name> -- arg1 arg2
```
