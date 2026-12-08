#!/usr/bin/env bash
# scripts/code-review-batcher.sh
# Context-optimized batching and manifest generator for Open Code Review.
# Feeds only targeted batches or lightweight symbol manifests into LLM context
# while strictly excluding secrets, binaries, databases, and build artifacts.

set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

# Strict exclusion regex (secrets, databases, build outputs, lockfiles)
EXCLUDE_REGEX='(\.env|\.dev\.vars|\.db$|\.db-wal$|\.db-shm$|\.sqlite|node_modules/|target/|dist/|dist-package/|pnpm-lock\.yaml|\.git/|test-results/|playwright-report/)'

# Logical review batches covering the entire codebase
declare -a BATCH_NAMES=(
  "01-cloud-worker"
  "02-rust-core-and-migrations"
  "03-rust-db-layer"
  "04-rust-tauri-commands"
  "05-rust-sync-engine"
  "06-rust-ai-metadata-services"
  "07-frontend-core-and-ui"
  "08-frontend-pages-media"
  "09-frontend-pages-workspace"
  "10-config-and-scripts"
)

get_batch_files() {
  local batch="$1"
  case "$batch" in
    1|01|01-cloud-worker)
      find cloud/src cloud/migrations cloud/wrangler.toml cloud/package.json -type f 2>/dev/null | sort
      ;;
    2|02|02-rust-core-and-migrations)
      find src-tauri/src/main.rs src-tauri/src/lib.rs src-tauri/src/error.rs src-tauri/src/state.rs src-tauri/src/credentials src-tauri/migrations src-tauri/Cargo.toml src-tauri/tauri.conf.json src-tauri/capabilities -type f 2>/dev/null | sort
      ;;
    3|03|03-rust-db-layer)
      find src-tauri/src/db -type f -name "*.rs" 2>/dev/null | sort
      ;;
    4|04|04-rust-tauri-commands)
      find src-tauri/src/commands -type f -name "*.rs" 2>/dev/null | sort
      ;;
    5|05|05-rust-sync-engine)
      find src-tauri/src/services/sync -type f -name "*.rs" 2>/dev/null | sort
      ;;
    6|06|06-rust-ai-metadata-services)
      find src-tauri/src/services/ai src-tauri/src/metadata src-tauri/src/services/*.rs -type f 2>/dev/null | sort -u
      ;;
    7|07|07-frontend-core-and-ui)
      find src/main.tsx src/App.tsx src/index.css src/lib src/store src/types src/components -type f \( -name "*.ts" -o -name "*.tsx" -o -name "*.css" \) 2>/dev/null | sort
      ;;
    8|08|08-frontend-pages-media)
      find src/pages -type f \( -name "GamesPage.tsx" -o -name "MoviesPage.tsx" -o -name "SeriesPage.tsx" -o -name "AnimePage.tsx" -o -name "BooksPage.tsx" -o -name "WebsitesPage.tsx" \) 2>/dev/null | sort
      ;;
    9|09|09-frontend-pages-workspace)
      find src/pages -type f \( -name "Dashboard.tsx" -o -name "InboxPage.tsx" -o -name "ProjectsPage.tsx" -o -name "AiPage.tsx" -o -name "SettingsPage.tsx" \) 2>/dev/null | sort
      ;;
    10|10-config-and-scripts)
      find package.json tsconfig.json vite.config.ts vitest.config.ts playwright.config.ts e2e scripts/package-arch.sh -type f 2>/dev/null | sort
      ;;
    *)
      echo "Unknown batch: $batch" >&2
      exit 1
      ;;
  esac | grep -Ev "$EXCLUDE_REGEX" || true
}

usage() {
  cat <<'EOF'
Usage: scripts/code-review-batcher.sh <command> [args]

Commands:
  --list                  List all review batches with file count, line count, and est. tokens
  --manifest              Emit a lightweight codebase map (files, line counts, key symbols)
  --batch <id|name>       Emit full numbered source for a single batch (e.g. 01 or 01-cloud-worker)
  --batch-files <id|name> List only the file paths in a batch
  --auto-chunks <max_ln>  Group all source files into size-bounded chunks of <= max_ln lines
  --changed [git_ref]     Emit git diff against git_ref (default: HEAD~1)
  --help                  Show this help message
EOF
}

cmd_list() {
  printf "%-30s %6s %8s %10s\n" "BATCH" "FILES" "LINES" "EST_TOKENS"
  printf "%-30s %6s %8s %10s\n" "------------------------------" "------" "--------" "----------"
  local grand_files=0 grand_lines=0 grand_bytes=0
  for b in "${BATCH_NAMES[@]}"; do
    local files
    files="$(get_batch_files "$b")"
    local fcount=0 lines=0 bytes=0
    if [[ -n "$files" ]]; then
      fcount="$(echo "$files" | wc -l)"
      lines="$(echo "$files" | xargs wc -l 2>/dev/null | tail -n 1 | awk '{print $1}')"
      bytes="$(echo "$files" | xargs wc -c 2>/dev/null | tail -n 1 | awk '{print $1}')"
    fi
    local tokens=$(( bytes / 4 ))
    printf "%-30s %6d %8d %10d\n" "$b" "$fcount" "$lines" "$tokens"
    grand_files=$(( grand_files + fcount ))
    grand_lines=$(( grand_lines + lines ))
    grand_bytes=$(( grand_bytes + bytes ))
  done
  printf "%-30s %6s %8s %10s\n" "------------------------------" "------" "--------" "----------"
  printf "%-30s %6d %8d %10d\n" "TOTAL" "$grand_files" "$grand_lines" "$(( grand_bytes / 4 ))"
}

cmd_manifest() {
  echo "# Codebase Review Manifest (Context-Optimized)"
  echo ""
  for b in "${BATCH_NAMES[@]}"; do
    echo "## Batch: $b"
    local files
    files="$(get_batch_files "$b")"
    while IFS= read -r f; do
      [[ -z "$f" || ! -f "$f" ]] && continue
      local ln
      ln="$(wc -l < "$f")"
      echo "- \`$f\` ($ln lines)"
      # Extract only high-signal declarations (commands, exported functions, tables)
      grep -nE '^(export (async )?(function|const|class|interface|type)|pub (async )?fn |#\[tauri::command\]|CREATE TABLE)' "$f" 2>/dev/null \
        | head -n 12 \
        | sed 's/^/    /' || true
    done <<< "$files"
    echo ""
  done
}

cmd_batch() {
  local batch="$1"
  local files
  files="$(get_batch_files "$batch")"
  if [[ -z "$files" ]]; then
    echo "No files found for batch: $batch" >&2
    exit 1
  fi
  echo "================================================================================"
  echo "REVIEW BATCH: $batch"
  echo "================================================================================"
  while IFS= read -r f; do
    [[ -z "$f" || ! -f "$f" ]] && continue
    echo ""
    echo ">>> FILE: $f ($(wc -l < "$f") lines) <<<"
    nl -ba "$f"
  done <<< "$files"
}

cmd_auto_chunks() {
  local max_lines="${1:-2500}"
  local chunk_idx=1
  local cur_lines=0
  echo "=== Chunk $chunk_idx (budget <= $max_lines lines) ==="
  for b in "${BATCH_NAMES[@]}"; do
    local files
    files="$(get_batch_files "$b")"
    while IFS= read -r f; do
      [[ -z "$f" || ! -f "$f" ]] && continue
      local ln
      ln="$(wc -l < "$f")"
      if (( cur_lines > 0 && cur_lines + ln > max_lines )); then
        echo "  [subtotal: $cur_lines lines]"
        chunk_idx=$(( chunk_idx + 1 ))
        cur_lines=0
        echo "=== Chunk $chunk_idx (budget <= $max_lines lines) ==="
      fi
      printf "  %5d  %s\n" "$ln" "$f"
      cur_lines=$(( cur_lines + ln ))
    done <<< "$files"
  done
  echo "  [subtotal: $cur_lines lines]"
}

cmd_changed() {
  local ref="${1:-HEAD~1}"
  git diff --stat "$ref" -- . ':!pnpm-lock.yaml'
  echo ""
  git diff "$ref" -- . ':!pnpm-lock.yaml'
}

case "${1:---help}" in
  --list)
    cmd_list
    ;;
  --manifest)
    cmd_manifest
    ;;
  --batch)
    [[ $# -lt 2 ]] && { echo "Missing batch id/name" >&2; exit 1; }
    cmd_batch "$2"
    ;;
  --batch-files)
    [[ $# -lt 2 ]] && { echo "Missing batch id/name" >&2; exit 1; }
    get_batch_files "$2"
    ;;
  --auto-chunks)
    cmd_auto_chunks "${2:-2500}"
    ;;
  --changed)
    cmd_changed "${2:-HEAD~1}"
    ;;
  --help|-h)
    usage
    ;;
  *)
    echo "Unknown option: $1" >&2
    usage
    exit 1
    ;;
esac
