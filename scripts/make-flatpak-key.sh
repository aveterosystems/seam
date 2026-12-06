#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only
# One-time, run by the maintainer on their own Mac. Makes the key that signs Seam's Flatpak repo
# (OpenPGP: what Flatpak checks every Linux update against), stores it as a `release` environment
# secret, keeps a backup encrypted to the maintainer's age key, writes its public half to
# apps/linux/flatpak/seam.gpg (commit that), and turns on GitHub Pages, which serves the repo.
# The key itself only ever exists in a temporary folder, deleted when this ends.
# Losing it means Linux users can't be offered updates until they add the repo again: save the
# backup it writes in your password manager, apart from the age key that opens it.
# Needs: GnuPG and age (brew install gnupg age), gh logged in as a repo admin, and an age key:
# `age-keygen -pq=false -o "$HOME/Seam key backup/age-identity.txt"`, then its public half
# (`age-keygen -y`) in age-recipient.txt beside it. Another folder: pass it as the first argument.
set -euo pipefail
repo="aveterosystems/seam"
root="$(cd "$(dirname "$0")/.." && pwd)"
folder="${1:-$HOME/Seam key backup}"
public="$root/apps/linux/flatpak/seam.gpg"
backup="$folder/seam-flatpak-key.asc.age"
for tool in gpg age gh; do
  command -v "$tool" >/dev/null || { echo "Needs $tool: brew install gnupg age gh" >&2; exit 1; }
done
recipient="$(tr -d '[:space:]' < "$folder/age-recipient.txt" 2>/dev/null || true)"
[[ "$recipient" =~ ^age1 ]] || { echo "No age key's public half in $folder/age-recipient.txt (see the top of this script)" >&2; exit 1; }
[ -e "$backup" ] && { echo "$backup already exists: not replacing the Flatpak key" >&2; exit 1; }
gh secret list --env release --repo "$repo" | grep -q '^FLATPAK_GPG_PRIVATE_KEY\b' \
  && { echo "The release environment already has FLATPAK_GPG_PRIVATE_KEY: not replacing it" >&2; exit 1; }

# Its own keyring, in a temporary folder: never the maintainer's own ~/.gnupg
umask 077
GNUPGHOME="$(mktemp -d)"
export GNUPGHOME
trap 'gpgconf --kill gpg-agent 2>/dev/null || true; rm -rf "$GNUPGHOME"' EXIT

# No passphrase: the age backup and the GitHub secret are what protect it, as for the other keys
gpg --batch --quiet --gen-key <<'EOF'
%no-protection
Key-Type: RSA
Key-Length: 4096
Key-Usage: sign
Name-Real: Seam Flatpak repo
Expire-Date: 0
%commit
EOF
fpr="$(gpg --list-secret-keys --with-colons | awk -F: '/^fpr/ { print $10; exit }')"
[[ "$fpr" =~ ^[0-9A-F]{40}$ ]] || { echo "Unexpected key fingerprint: $fpr" >&2; exit 1; }

# The backup first, and proven to open, so a key on GitHub always has one
gpg --batch --armor --export-secret-keys "$fpr" | age -r "$recipient" > "$backup"
if [ -f "$folder/age-identity.txt" ]; then
  age -d -i "$folder/age-identity.txt" "$backup" | gpg --batch --show-keys --with-colons 2>/dev/null | grep -q "^fpr:::::::::$fpr:" \
    || { rm -f "$backup"; echo "The backup didn't open to the same key: nothing stored" >&2; exit 1; }
fi
gpg --batch --armor --export-secret-keys "$fpr" | gh secret set FLATPAK_GPG_PRIVATE_KEY --env release --repo "$repo"
gpg --batch --export "$fpr" > "$public"
# Pages, built by the flatpak-repo workflow rather than from a branch
gh api "repos/$repo/pages" >/dev/null 2>&1 || gh api -X POST "repos/$repo/pages" -f build_type=workflow >/dev/null
# Pages' environment only deploys from main by default: the workflow runs on a release's v* tag
gh api -X PUT "repos/$repo/environments/github-pages" --input - >/dev/null <<'JSON'
{"deployment_branch_policy":{"protected_branches":false,"custom_branch_policies":true}}
JSON
for policy in "main branch" "v* tag"; do
  name="${policy% *}" type="${policy#* }"
  gh api "repos/$repo/environments/github-pages/deployment-branch-policies" --jq '.branch_policies[].name' | grep -qxF "$name" \
    || gh api -X POST "repos/$repo/environments/github-pages/deployment-branch-policies" -f name="$name" -f type="$type" >/dev/null
done
cat <<EOF
Done. Flatpak key $fpr:
  - stored as the release environment's FLATPAK_GPG_PRIVATE_KEY secret
  - its public half in apps/linux/flatpak/seam.gpg: commit it
  - its only other copy: $backup
    Save that file in your password manager now, and age-identity.txt somewhere apart from it,
    then delete both from this folder: together on one disk they're the key in the clear.
EOF
