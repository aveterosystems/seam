# Security policy

Seam's whole purpose is that nobody but your own two devices can read what passes between them. We treat any weakness in that as the most serious kind of bug.

## Reporting a vulnerability

**Please don't open a public issue.** Report privately through GitHub:

**[Report a vulnerability →](https://github.com/aveterosystems/seam/security/advisories/new)**

Include what you found, how to reproduce it, and what an attacker could do with it. A proof of concept helps, but isn't required.

| | What to expect |
|---|---|
| Acknowledgement | Within 3 working days |
| First assessment | Within 10 working days |
| Fix and disclosure | Coordinated with you. We aim to ship a fix within 90 days and credit you in the release notes, unless you'd rather stay anonymous. |

## In scope

- The crypto core (`core/`): key handling, pairing and identity pinning, session setup, message and file encryption, padding
- The protocol (`protocol/`): anything that lets a network attacker, someone on your Wi‑Fi or a Tor relay learn, alter, replay or forge content, or pair with your Mac
- The direct link and Tor path (`core/seam-core/src/lan.rs`, `core/seam-tor`): who can connect or find the Mac's onion service, and anything that leaks keys or addresses
- The apps (`apps/`): key storage, anything that sends content outside the end-to-end encryption, never-sync rules (passwords, sensitive notifications)
- Releases (`.github/workflows/release.yml`, `scripts/`, `release/`): anything that could get an unreviewed build signed or published
- Updates (Sparkle on the Mac, `Updates.kt` on Android): anything that could get an update installed that Seam's release workflow didn't sign

## Out of scope

- Attacks that need a device that's already compromised (malware running as the user, a rooted phone with the attacker in control)
- Blocking or slowing a connection (jamming the Wi‑Fi, a network that blocks Tor), unless it also breaks confidentiality or integrity
- Vulnerabilities in libsignal itself: please report those to Signal at security@signal.org. Tell us too, so we can pin a fixed version.
- Vulnerabilities in Arti or the Tor network: please report those to the Tor Project (https://support.torproject.org/misc/bug-or-feedback/). Tell us too, so we can update Arti.

## Supported versions

Seam is in early development. Until 1.0, only the [latest release](https://github.com/aveterosystems/seam/releases/latest) and the latest commit on `main` get security fixes.

## Checking a release

Each release is built by `.github/workflows/release.yml` from a tag on `main`, signed in a separate job that needs the maintainer's approval, and checked against the signing-certificate fingerprints pinned in [`release/`](release/). Its notes show how to verify the build attestations and fingerprints. A release signed by any other certificate isn't ours: please report it.

Every release is built by GitHub Actions from a tagged commit, and every file carries a GitHub attestation that proves it. With the [GitHub CLI](https://cli.github.com):

```sh
gh attestation verify Seam-<version>-mac.zip --repo aveterosystems/seam \
  --signer-workflow aveterosystems/seam/.github/workflows/release.yml \
  --source-ref refs/tags/v<version>
```

Run the same for `Seam-<version>-android.apk` and the Linux files. Then check the files are signed by Seam. These fingerprints never change; if one ever does, don't install it.

| App | Signing certificate SHA-256 | Check with |
|---|---|---|
| Android | `8da099e274277f70752f943f5081a163d10a434192adee0fc630478844c7459a` | `apksigner verify --print-certs` |
| Mac | `2049f2317d0b7caeac304b764586b661c8e9393a5a6f8328104bd07cdc05c06a` | `codesign -d --extract-certificates`, then `shasum -a 256` |
| Linux (Flatpak repo key) | `5BDE2486390C840E44DFC6F4EC4F1E034BDA0CAB` (OpenPGP fingerprint) | `gpg --show-keys apps/linux/flatpak/seam.gpg` |

The same fingerprints are kept in [`release/`](release/). On Linux, Flatpak checks every update against the key Seam was first installed with. To check that key before the first install, see that the `.flatpakref` carries the fingerprint above:

```sh
curl -sL https://aveterosystems.github.io/seam/com.avetero.Seam.flatpakref | sed -n 's/^GPGKey=//p' | base64 -d | gpg --show-keys
```

## How Seam is protected

- End-to-end encryption with the Signal Protocol, through Signal's own libsignal (pinned release): PQXDH post-quantum session setup and the triple ratchet
- One shared Rust core for every app: no crypto is implemented twice, and none is home-made
- Peer keys pinned at pairing by QR code: never trusted on first use
- Fixed-size padding and envelopes bound to their ciphertext
- No server carries your messages: on the same Wi‑Fi the devices talk directly; elsewhere the phone reaches the Mac's private onion service through Tor, which only the paired phone can find, and which hides where both devices are
- Every connection, on Wi‑Fi or through Tor, is a second encrypted, mutually authenticated channel (Noise, then each side signs with the key pinned at pairing)
- Security properties are tested in `core/seam-core`, the Swift and Kotlin bindings and the apps; the threat model lists what isn't covered yet
- An independent audit is planned before 1.0

## What the tests prove, and what they don't

Privacy claims are easy to make. Seam's are checked by automated tests in Rust, Swift and Kotlin, and CI runs them on every change:

- 🚫 **No Google tracking, enforced.** The Android build fails if Firebase, Google's telemetry transport or ML Kit ever sneaks in through a dependency.
- 📏 **Size gives nothing away.** Tests prove an encrypted message doesn't reveal how long the original was.
- 🛡️ **Forgeries bounce off.** Tampered, replayed and unknown-sender messages are all rejected.
- 🧅 **Invisible on Tor.** A test on the real Tor network shows only your paired phone can even find your computer, and that Tor keys never touch the disk. This one needs the live network, so it's run by hand, not by CI.
- ⏸️ **Paused means paused.** Pause Seam, on the phone or from your computer, and tests check the phone makes no connections and reads no notifications or clipboard until you resume.

What the tests don't do, so you know exactly what you're getting:

- The no-tracking check looks for known Google libraries. It doesn't watch every connection the app makes.
- The Mac and Linux apps have no tracking libraries, but no test enforces that yet.
- Tests prove the code does what it says. They're not a replacement for an outside security review.
