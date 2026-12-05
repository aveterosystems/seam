# Contributing to Seam

Thanks for helping. Seam is a security product first, so the bar for changes is high, but the process is simple.

## Before you start

- **Security issues** never go in public issues or pull requests. See [SECURITY.md](SECURITY.md).
- For anything bigger than a bug fix, **open an issue first** so we can agree on the approach before you write it.
- By contributing, you agree your contribution is licensed under the project's [AGPL-3.0-only](LICENSE) licence, or GPL-3.0-or-later inside `apps/linux/gnome-extension/` (extensions.gnome.org takes only licences compatible with GNOME Shell's GPL-2.0-or-later).

## The rules every change follows

1. **Content never leaves a device unencrypted.** Every payload goes through `core/seam-core` before any transport, the local network included.
2. **No crypto outside `core/seam-core`.** The apps call the generated bindings; they never encrypt, sign or derive keys themselves.
3. **No home-made cryptography.** Only libsignal and audited RustCrypto crates.
4. **Never trust a key on first use.** Peers are pinned at pairing.
5. **The network learns nothing new.** No new plaintext envelope field that reveals content, type, real size or device identity.
6. **Never log** message contents, keys, phone numbers, contact or file names, or IP addresses.
7. **Every security property has a test.** If a change claims or relies on one, it proves it.
8. **The phone never holds a connection it doesn't need.** On battery it connects to send, when the screen turns on, and for a short window after activity (longer when a notification can be replied to), then disconnects and lets Tor go dormant. Pings on any held connection are as rare as the network allows.

## Setting up

| You'll need | For |
|---|---|
| Rust (rustup) | `core/`. The toolchain is pinned in `core/rust-toolchain.toml` and installed automatically. |
| `protoc` | libsignal's build, and `scripts/gen-protocol.sh` |
| Xcode 26+ and XcodeGen | The Mac app |
| JDK 17, the Android SDK, NDK 29, cargo-ndk | The Android app |
| GTK 4.16+ and libadwaita 1.7+ with their development files; `flatpak-builder` with the GNOME 51 SDK for the Flatpak | The Linux app |
| Node 22 | Linting `protocol/` locally (`npx @bufbuild/buf`) |

Each part's README explains how to build and test it: [core](core/README.md), [protocol](protocol/README.md), [Mac](apps/mac/README.md), [Linux](apps/linux/README.md), [Android](apps/android/README.md), [scripts](scripts/README.md).

## Making a change

1. Branch from `main`, named `type/what` (`feat/nightly-builds`, `fix/issue-123`).
2. Keep generated code in sync. CI fails if it drifts:
   - Changed `protocol/`? Run `scripts/gen-protocol.sh`.
   - Changed `core/seam-ffi`'s API? Run `scripts/gen-bindings.sh`.
3. Run the tests for the parts you touched. CI runs everything a change affects.
4. Open a pull request saying what changed and why. Keep it focused: one change per PR. Title it `type(scope): sentence`, like `fix(android): storage is read off the main thread`:
   - **type:** `feat` (something new), `fix`, `perf`, or `chore`, `ci`, `docs`, `refactor`, `test`.
   - **scope:** `mac`, `android`, `linux`, `core`, `protocol`, `release`, `ci` or `docs`.
   - **sentence:** plain words for people using Seam, starting lower case. PRs are squash-merged, so the title becomes the commit on `main`, and `scripts/release.sh` drafts the changelog from the `feat`, `fix` and `perf` ones (without the prefix); the rest stay out of it.

## Review

**Every pull request gets a security-focused review before it merges.** Passing CI isn't enough.

1. **Automated review by [CodeRabbit](https://coderabbit.ai).** It reviews every pull request when it opens and again on each push, against the rules above ([`.coderabbit.yaml`](.coderabbit.yaml)): trust-on-first-use leaks, pairing and direct-link bypasses, replay and binding, nonce reuse, panics on untrusted input, anything sensitive logged, and claims without tests. Each finding is an inline comment that opens a review thread. Comment `@coderabbitai review` to ask for a review again.
2. **Fix before merge.** Security findings are fixed in the PR, each with a test. Other findings are fixed, or accepted with a reason in the thread (a follow-up issue if it's deferred).
3. **Line-by-line reading** by the maintainer for anything in `core/` or `protocol/`.
4. **`main` is protected.** Changes land only through a pull request, with all five CI checks (`core`, `protocol`, `android`, `mac`, `linux`) passing and every review thread resolved. Squash merges only, and nobody can bypass this, admins included.

An independent security audit is planned before 1.0. Review here is meant to make that audit short, not replace it.

### Closing a finding

**Every thread gets a reply before it's resolved. Nothing is resolved silently.** The reply takes one of three forms:

```markdown
**✅ Fixed** in abc1234
What changed, in one line.
**Proven by:** `test_name_one`, `test_name_two`
```

```markdown
**⚖️ Accepted** (not for security findings)
Why it's acceptable as it stands, what part was fixed, and the follow-up issue if it's deferred (#NN).
```

```markdown
**↩️ Disputed**
Why the finding doesn't apply, with the evidence (code, test, or docs).
```

When to resolve:

| Reply | Resolved when | By |
|---|---|---|
| ✅ Fixed | CI is green on the fixing commit | The PR author |
| ⚖️ Accepted | Not a security finding, and the reason (and any follow-up issue) is written | The PR author |
| ↩️ Disputed | **The maintainer agrees.** It stays open until then. | The maintainer only |

Disputed threads stay open on purpose: an author doesn't get to dismiss a finding about their own code.

## Code style

- Rust: `cargo fmt` and `cargo clippy -- -D warnings`.
- Protobuf: `buf format` and `buf lint`. Never reuse or renumber a field.
- Swift, Kotlin: follow the surrounding code. Files stay small (about 300 lines at most), split by responsibility.
- New source files start with `SPDX-License-Identifier: AGPL-3.0-only` in a comment (`GPL-3.0-or-later` in the GNOME extension).
- Comments say *why*, not what.

## Adding a feature

A feature is one Protobuf message in `protocol/seam/v1/` (taking the next free block of ten field numbers), its shared rules in `core/seam-core/src/features/<feature>/` ([decision 0011](docs/decisions/0011-feature-logic-in-seam-core.md)), and one module per side:

- **Computers** (the Mac and Linux): `core/seam-computer/src/features/<feature>.rs`, with its `Command` and `View`, a field in `Features` and its line in each of `Features`' hooks (receive, connected, reset, command, view). Any OS hook is a small trait the app implements; the app shows the `View` and sends the `Command`.
- **The phone:** a module behind Android's `Feature` interface (receive, on connected, reset when the other device is forgotten), listed in `SeamApplication`.

A feature's capability string goes in the core's catalogue (`catalogue::CAPABILITIES`), so the other device knows what it can send.

## Releasing

One release per version, tagged `vX.Y.Z`, with every app attached: Android, the Mac and Linux (a Flatpak per architecture, and the GNOME extension). The apps share a protocol version and ship together.

Which number goes up:

| Release | When | Example |
|---|---|---|
| `patch` (0.2.0 → 0.2.1) | Fixes and small improvements to what's already there. No new feature, no protocol change | A crash fix, a clearer setting, update checks that run more often |
| `minor` (0.2.1 → 0.3.0) | Something new a user would notice: a feature, a new protocol message or capability. Older apps keep working with it | Phone notifications on the Mac, file transfer |
| `major` (0.3.0 → 1.0.0) | A change older apps can't work with (they must both update, or pair again), or 1.0 itself once Seam is stable | A new protocol version, new pairing |

If a release has both, the bigger one wins: a fix plus a new feature is `minor`.

1. **Once:** the maintainer runs `scripts/make-release-keys.sh` on their own Mac. It sets up a `release` environment (only `v*` tags, needs the maintainer's approval) and a ruleset so only admins can create, move or delete `v*` tags. It makes the Android signing key and Seam's Mac certificate (self-signed, not Apple's) in an encrypted disk image, stores them as `release` environment secrets, and writes their public fingerprints to `release/`. Commit those two files. Then `scripts/make-update-key.sh` makes the Mac update key (Ed25519, for Sparkle) in the same disk image, stores it as a `release` secret, and writes its public half into `apps/mac/Config/Release-Info.plist`; commit that too. Then `scripts/make-nightly-environment.sh` makes the `nightly` environment (main only, no reviewer) and copies the same keys into it from the disk image, for nightly builds. Before the first Linux release, `scripts/make-flatpak-key.sh` makes the Flatpak repo's signing key in the same disk image, stores it as a `release` secret, writes its public half to `apps/linux/flatpak/seam.gpg` (commit it: `check-release.sh` refuses a release without it), and turns on GitHub Pages, which serves the repo.
2. On an up-to-date `main`, run `scripts/release.sh patch` (or `minor`, `major`, or `X.Y.Z`). It raises `versionName` and `versionCode` in `apps/android/app/build.gradle.kts` and `MARKETING_VERSION` and `CURRENT_PROJECT_VERSION` in `apps/mac/project.yml` (`scripts/set-version.sh`; build numbers are minutes since 2026, from `scripts/build-number.sh`, shared with nightlies so every later build is higher), and the README status lines; drafts the `CHANGELOG.md` section for the release from the merged PR titles and opens it in your `$EDITOR` (write it for people using Seam: it's shown in the GitHub release, Sparkle's update window on the Mac, and the Update card on Android); opens the release PR; waits for its checks; merges it; and tags the merge commit `vX.Y.Z`.
3. By hand instead: make those edits in a PR, and after it merges, `git tag -a vX.Y.Z origin/main -m "Seam X.Y.Z" && git push origin vX.Y.Z`.
4. The `release` workflow (`scripts/check-release.sh`) checks the tag is on `main`, that both versions match it and both build numbers went up, that `CHANGELOG.md` has a section for it, and that the pins are well formed. Then:
   - it builds every app with no secrets;
   - it waits for the maintainer to approve the `release` environment;
   - it signs in separate jobs, checking the signatures match the pinned fingerprints;
   - it signs the Mac update and a signed `appcast.xml` (Sparkle's feed) with the update key;
   - it opens a **draft** release with `SHA256SUMS` and build attestations.

   Read the draft, then publish it.

   Publishing starts the `flatpak-repo` workflow: it checks the Linux builds' attestations, waits for your approval of the `release` environment again, signs them into Seam's Flatpak repo and deploys it to GitHub Pages, where Software, Discover and `flatpak update` find it. The repo holds only the latest release, so publish releases in version order: the workflow refuses one that isn't the latest, since Flatpak won't "update" to an older build.

### Nightly builds

Each night at 02:00 UTC, if `main` has changed since the last nightly, the same `release` workflow builds `main` as the next patch's pre-release (`0.3.1-nightly.202611030200`, from `scripts/nightly-version.sh`) and publishes it straight away as a `nightly-…` pre-release, signed in the `nightly` environment. **Run workflow** on the `release` workflow builds one now. It also keeps `appcast.xml` on the `nightly` release, the one fixed feed the Mac follows for nightlies.

People get nightlies only with **Settings › Updates › Nightly builds** on: the Mac's Sparkle then reads the nightly feed, and Android looks at recent pre-releases too. GitHub's "latest release", which everyone else follows, skips pre-releases. A nightly is signed with Seam's keys, so it installs over Seam and keeps the pairing; turning Nightly builds off keeps the nightly until a newer release comes out.

**Accepted risk: nightly signing has no human gate.** The `nightly` environment holds the same Android, Mac and Sparkle keys as `release` (a nightly must be signed by them to install over Seam), and it signs every night without an approval. So anything that reaches `main`, including a change to `release.yml` or the signing scripts, runs with those keys unattended; stable releases still need the maintainer's approval. This was chosen on 2 Nov 2026 because today only the maintainer merges, every change comes through a reviewed PR with required checks, and an approval from the same account would add little (a stolen account approves too). The real boundary is the maintainer's GitHub account: keep it on a passkey or hardware second factor. **Revisit** when anyone else can merge, when outside contributors' PRs become common, or before 1.0: then add a required reviewer to `nightly`, or move the keys into a signing service they can't be copied out of.

Publishing makes it the latest release, which is what the Mac and Android update checks look at: the Mac reads `releases/latest/download/appcast.xml`, the Android GitHub build reads the latest release's APK and `SHA256SUMS`. Drafts are never offered. Publishing also starts the `flatpak-repo` workflow, which waits for the maintainer to approve the `release` environment, signs the release's Linux builds into Seam's Flatpak repo and deploys it to GitHub Pages, where Software, Discover and `flatpak update` find it. Nightlies stay out of the repo.

The Mac app isn't notarized (that needs a paid Apple Developer account), so the first download needs **Open Anyway** in System Settings once; after that Sparkle installs updates. `release/notes.md` explains it to users.
