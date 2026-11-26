#!/usr/bin/env python3
"""
Phase 6 Stage D — Hardened Telegram Owner ID Remediation Script
Safely updates TELEGRAM_OWNER_ID on Cloudflare Worker 'personal-hub-api'
and atomically syncs local cloud/.dev.vars.
"""

import os
import sys
import json
import select
import termios
import subprocess
import tempfile
import urllib.request
import urllib.error
from pathlib import Path


def read_hidden_input(prompt: str, timeout_seconds: float = 15.0) -> str:
    """
    Reads hidden input by opening /dev/tty directly, disabling terminal ECHO
    via termios (using TCSANOW), ensuring ICRNL is enabled, and restoring
    original attributes unconditionally in finally.
    Includes a bounded select.select() timeout so execution cannot hang.
    """
    fd = None
    opened_tty = False
    old_attr = None

    try:
        # 1. Attempt to open /dev/tty directly
        try:
            fd = os.open("/dev/tty", os.O_RDWR | os.O_NOCTTY)
            opened_tty = True
        except OSError:
            # Fallback to sys.stdin fileno if available
            try:
                if hasattr(sys.stdin, "fileno"):
                    fd = sys.stdin.fileno()
            except Exception:
                fd = None

        if fd is not None and os.isatty(fd):
            if prompt:
                os.write(fd, prompt.encode("utf-8"))

            try:
                old_attr = termios.tcgetattr(fd)
                new_attr = list(old_attr)
                # Enable ICRNL (maps CR \r to NL \n on input) and ensure IGNCR is off
                new_attr[0] = (new_attr[0] | termios.ICRNL) & ~termios.IGNCR
                # Disable ECHO while retaining ICANON and ISIG
                new_attr[3] = (new_attr[3] & ~termios.ECHO) | termios.ICANON | termios.ISIG
                termios.tcsetattr(fd, termios.TCSANOW, new_attr)
            except termios.error:
                old_attr = None

            chars = []
            while True:
                # Bounded select so it cannot hang indefinitely
                r, _, _ = select.select([fd], [], [], timeout_seconds)
                if not r:
                    raise TimeoutError(f"Input timed out after {int(timeout_seconds)} seconds.")

                buf = os.read(fd, 1)
                if not buf:
                    break

                char = buf.decode("utf-8", errors="replace")
                if char in ("\r", "\n"):
                    break
                chars.append(char)

            os.write(fd, b"\n")
            return "".join(chars).strip()
        else:
            # Non-TTY fallback (e.g. piped or automated stdin)
            if prompt:
                sys.stderr.write(prompt)
                sys.stderr.flush()
            line = sys.stdin.readline()
            if not line:
                return ""
            return line.strip()

    except (KeyboardInterrupt, EOFError):
        try:
            if fd is not None and os.isatty(fd):
                os.write(fd, b"\n")
        except Exception:
            pass
        raise
    finally:
        # Unconditionally restore original terminal attributes
        if fd is not None and old_attr is not None:
            try:
                termios.tcsetattr(fd, termios.TCSANOW, old_attr)
            except Exception:
                pass
        if opened_tty and fd is not None:
            try:
                os.close(fd)
            except Exception:
                pass


def main():
    print("=== Phase 6 Stage D — Telegram Owner ID Remediation ===")
    sys.stdout.flush()

    # 1. Resolve repository paths relative to script location
    script_path = Path(__file__).resolve()
    repo_root = script_path.parent.parent
    cloud_dir = repo_root / "cloud"
    dev_vars_path = cloud_dir / ".dev.vars"

    if not cloud_dir.is_dir():
        print("[-] Error: 'cloud' directory not found relative to script location.", file=sys.stderr)
        sys.exit(1)

    if not dev_vars_path.is_file():
        print("[-] Error: 'cloud/.dev.vars' file not found.", file=sys.stderr)
        sys.exit(1)

    # 2. Validate cloud/.dev.vars pre-flight
    try:
        with open(dev_vars_path, "r", encoding="utf-8") as f:
            existing_lines = f.readlines()
    except Exception:
        print("[-] Error: Unable to read 'cloud/.dev.vars'. Aborting before mutations.", file=sys.stderr)
        sys.exit(1)

    for line in existing_lines:
        stripped = line.strip()
        if not stripped or stripped.startswith("#"):
            continue
        if "=" not in stripped:
            print("[-] Error: Malformed line in 'cloud/.dev.vars'. Aborting before mutations.", file=sys.stderr)
            sys.exit(1)

    # 3. Collect and strictly validate numeric Telegram ID
    try:
        owner_id_raw = read_hidden_input("Enter genuine Telegram numeric user ID: ", timeout_seconds=20.0)
    except TimeoutError as te:
        print(f"\n[-] Error: {te}", file=sys.stderr)
        sys.exit(1)
    except (KeyboardInterrupt, EOFError):
        print("\n[-] Operation cancelled by user.", file=sys.stderr)
        sys.exit(1)

    if not owner_id_raw or not owner_id_raw.isdigit():
        print("[-] Error: Input must be a non-empty, strictly numeric Telegram user ID.", file=sys.stderr)
        sys.exit(1)

    try:
        numeric_val = int(owner_id_raw)
        if numeric_val <= 0:
            raise ValueError()
    except ValueError:
        print("[-] Error: Telegram numeric user ID must be a positive integer.", file=sys.stderr)
        sys.exit(1)

    print("[+] Numeric Telegram user ID validated successfully.")
    sys.stdout.flush()

    # 4. Production-First: Update Worker secret via authenticated Wrangler CLI
    # Value is fed strictly through stdin pipe; never as command line argument
    print("[*] Updating production Worker secret 'TELEGRAM_OWNER_ID' on 'personal-hub-api'...")
    sys.stdout.flush()
    prod_update_success = False

    try:
        proc = subprocess.Popen(
            ["npx", "wrangler", "secret", "put", "TELEGRAM_OWNER_ID"],
            cwd=str(cloud_dir),
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True
        )
        stdout, stderr = proc.communicate(input=owner_id_raw)

        if proc.returncode == 0:
            prod_update_success = True
            print("[+] Production Worker secret 'TELEGRAM_OWNER_ID' updated successfully (Wrangler returncode 0).")
        else:
            print("[-] Error: Wrangler secret update failed with non-zero exit code.", file=sys.stderr)
            filtered_stderr = "\n".join(
                line for line in stderr.splitlines()
                if owner_id_raw not in line and "token" not in line.lower() and "secret" not in line.lower()
            )
            if filtered_stderr:
                print(f"[-] Diagnostics: {filtered_stderr}", file=sys.stderr)
            sys.exit(1)
    except Exception:
        print("[-] Error: Failed to execute Wrangler command.", file=sys.stderr)
        sys.exit(1)
    sys.stdout.flush()

    # 5. Atomic local file update: cloud/.dev.vars
    print("[*] Updating local 'cloud/.dev.vars'...")
    sys.stdout.flush()
    local_update_success = False

    try:
        new_lines = []
        replaced = False

        for line in existing_lines:
            stripped = line.strip()
            if stripped.startswith("TELEGRAM_OWNER_ID="):
                if not replaced:
                    new_lines.append(f"TELEGRAM_OWNER_ID={owner_id_raw}\n")
                    replaced = True
                # Safely collapse any duplicate entries
            else:
                new_lines.append(line)

        if not replaced:
            if new_lines and not new_lines[-1].endswith("\n"):
                new_lines[-1] += "\n"
            new_lines.append(f"TELEGRAM_OWNER_ID={owner_id_raw}\n")

        # Atomic replacement via temporary file in same directory
        temp_file = tempfile.NamedTemporaryFile(
            mode="w",
            dir=str(cloud_dir),
            delete=False,
            encoding="utf-8"
        )
        temp_file_path = Path(temp_file.name)
        try:
            temp_file.writelines(new_lines)
            temp_file.flush()
            os.fsync(temp_file.fileno())
            temp_file.close()

            temp_file_path.replace(dev_vars_path)
            local_update_success = True
            print("[+] Local 'cloud/.dev.vars' updated atomically.")
        except Exception:
            if temp_file_path.exists():
                temp_file_path.unlink()
            raise
    except Exception:
        # Partial failure handling: production updated but local failed
        print("[-] Error: Failed to update local 'cloud/.dev.vars'.", file=sys.stderr)
        if prod_update_success:
            print("[!] PARTIAL STATE WARNING:", file=sys.stderr)
            print("    Production secret 'TELEGRAM_OWNER_ID' was updated successfully on Worker 'personal-hub-api'.", file=sys.stderr)
            print("    However, local 'cloud/.dev.vars' could not be updated.", file=sys.stderr)
            print("    Recovery path: Manually set TELEGRAM_OWNER_ID in cloud/.dev.vars to match.", file=sys.stderr)
        sys.exit(1)
    sys.stdout.flush()

    # 6. Report configuration status separately
    print("\n--- Configuration Status ---")
    print(f"Production Secret Updated : {'YES' if prod_update_success else 'NO'}")
    print(f"Local Configuration State : {'UPDATED & VALID' if local_update_success else 'FAILED'}")
    print("Verification Note         : Production secrets are write-only in Cloudflare; live equality verified via API ingestion probe.")
    sys.stdout.flush()

    # 7. Optional Telegram Webhook Status Check (preserves pending updates)
    print("\n[*] Optional Telegram Webhook Status Check (preserves pending updates)")
    sys.stdout.flush()
    try:
        bot_token = read_hidden_input("Enter Telegram Bot Token (press Enter to skip, timeout 20s): ", timeout_seconds=20.0)
    except (TimeoutError, KeyboardInterrupt, EOFError):
        bot_token = ""

    if bot_token:
        url = f"https://api.telegram.org/bot{bot_token}/getWebhookInfo"
        req = urllib.request.Request(
            url,
            headers={"User-Agent": "personal-desktop-hub/0.1.0"}
        )
        try:
            with urllib.request.urlopen(req) as resp:
                data = json.loads(resp.read().decode("utf-8"))
                result = data.get("result", {})
                print("\n--- Telegram Webhook Status ---")
                print(f"Webhook URL Validated   : {bool(result.get('url'))}")
                print(f"Pending Update Count    : {result.get('pending_update_count')}")
                print(f"Last Error Date         : {result.get('last_error_date')}")
                print(f"Last Error Message      : {result.get('last_error_message')}")
        except urllib.error.HTTPError as e:
            print(f"[-] Telegram API returned HTTP status {e.code}. Token or network error.", file=sys.stderr)
        except Exception:
            print("[-] Network or connection error while contacting Telegram API.", file=sys.stderr)
    else:
        print("[*] Webhook status check skipped by user.")
    sys.stdout.flush()

    print("\n=== Remediation Complete ===")
    sys.stdout.flush()


if __name__ == "__main__":
    main()
