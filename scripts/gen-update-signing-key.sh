#!/usr/bin/env bash
# Creates the Ed25519 key pair that signs Ixo releases for the in-app updater.
#
# Run this once, on your own computer (never in CI). It needs OpenSSL 3 (Linux, macOS with
# Homebrew openssl, or Git Bash on Windows).
#
#   bash scripts/gen-update-signing-key.sh [output-dir]
#
# It writes:
#   ixo-update-signing.pem  private key: goes ONLY into the GitHub secret IXO_UPDATE_SIGNING_KEY
#   ixo-update-signing.pub  public key (base64): goes into the repository variable IXO_UPDATE_PUBKEY
#
# Keep the private key file somewhere safe and offline (a password manager is fine). If it is
# lost, future updates cannot be signed with the same key and users would have to reinstall.
set -euo pipefail

OUT_DIR="${1:-$HOME/ixo-update-signing}"
PRIV="$OUT_DIR/ixo-update-signing.pem"
PUB="$OUT_DIR/ixo-update-signing.pub"

if ! openssl version 2>/dev/null | grep -qE "^OpenSSL ([3-9]|[1-9][0-9])"; then
    echo "OpenSSL 3 or newer is required (found: $(openssl version 2>/dev/null || echo none))." >&2
    exit 1
fi
if [[ -e "$PRIV" ]]; then
    echo "$PRIV already exists; refusing to overwrite an existing signing key." >&2
    exit 1
fi

mkdir -p "$OUT_DIR"
chmod 700 "$OUT_DIR"
umask 077
openssl genpkey -algorithm ed25519 -out "$PRIV"
openssl pkey -in "$PRIV" -pubout -outform DER | tail -c 32 | base64 | tr -d '\n' > "$PUB"
chmod 600 "$PRIV"

cat <<EOF

Key pair created in $OUT_DIR

Next, add both to GitHub (repository owner or admin), with the GitHub CLI:

  gh secret set IXO_UPDATE_SIGNING_KEY --repo ixo-project/ixo < "$PRIV"
  gh variable set IXO_UPDATE_PUBKEY --repo ixo-project/ixo --body "$(cat "$PUB")"

or in the browser: Settings > Secrets and variables > Actions
  - Secrets tab   > New repository secret   > IXO_UPDATE_SIGNING_KEY = contents of $PRIV
  - Variables tab > New repository variable > IXO_UPDATE_PUBKEY      = $(cat "$PUB")

The public key is not secret. Never paste the private key into a chat, an issue or a commit.
EOF
