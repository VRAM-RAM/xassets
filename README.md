# XAssets

`xassets` keeps heavy game assets out of the repository and manages them in a
Forgejo asset repository.

## Setup

Run commands from anywhere inside a Git repository. XAssets finds the
repository root by walking upward for `.git`.

```bash
export XASSETS_RAW_SOURCE_REPO="http://192.168.1.80:3000/<user_name>/<repo>"
export TOKEN="your-forgejo-token"   # optional for public reads, needed for push/fetch on private repos
xassets init
```

- Raw downloads use `<repo>/raw/config.json` and the `{type}`/`{name}` template
  in its `dl` field.
- Uploads and remote listings use Forgejo's
  `/api/v1/repos/<owner>/<repo>/contents/...` API with
  `Authorization: token $TOKEN`.

## Commands

| Command | Purpose |
| --- | --- |
| `init` | Create the `indexes/` and per-user temporary directories. |
| `add <asset> [--type TYPE] [--force]` | Download one asset, verify its checksum, and install it locally. |
| `push <asset> [--type TYPE] [--force]` | Upload one local asset and create/update its `.cks`. |
| `push --all [--force]` | Upload every local managed asset. |
| `pull [--force]` | Download indexed assets that are missing locally. |
| `restore [--force]` | Re-download every indexed asset, overwriting local copies. |
| `remove` / `rm <asset> [--type TYPE]` | Delete one local file; keep its `.cks`. |
| `remove --all [--type TYPE]` | Delete local files; keep all project checksums. |
| `delete <asset> [--type TYPE]` | Delete one local file and its `.cks`. |
| `clear [--yes]` | Confirm and delete every local file and every checksum index. |
| `list` | Colored, indexed table of local assets and checksum status. |
| `fetch` | Colored, indexed table of remote assets and local/cks status. |
| `readme -n <PROJECT_NAME>` | Push an uptated `README.md` to the assets repository. |

`--type`/`-t` is optional when the extension is unambiguous. A checksum
mismatch is rejected unless `--force` is passed.

## Layout

- Local files: `<repo-root>/<type>/<filename>` (centralized in
  `AssetType::local_dir` so the project can later remap categories to
  `game/assets/...` or `art/`).
- Project indexes: `indexes/<type>/<sharded>/<filename>.cks`, for example
  `indexes/models/tr/ad/trade_office.glb.cks`. Checksums are committed with
  the project; they are not gitignored.
- Temporary downloads: per-user data directory under `xassets/tmp/`.

## Development

```bash
cargo fmt -p xassets --check
cargo clippy -p xassets --all-targets -- -D warnings
cargo test -p xassets
```

The integration test starts a local mock Forgejo server and exercises add,
push, pull, restore, remove, delete, clear, list, fetch, authentication, and
checksum-force behavior.

## License : CeCiLL