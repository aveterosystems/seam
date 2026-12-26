// SPDX-License-Identifier: AGPL-3.0-only
import AppKit
import SeamCore
import SeamSession
import SwiftUI

/// Board M02, filling the window while no phone is paired. Left: what to do and why it's safe.
/// Right: the code to scan, then the code to compare. The window starts and ends the code as this
/// page comes and goes (`WindowPage.pairingMove`).
struct PairingView: View {
    let controller: SeamController
    /// The window is out of screenshots now. Until it is, no code is drawn.
    let shielded: Bool
    @State private var shown = false
    @Environment(\.accessibilityReduceMotion) private var reduce

    var body: some View {
        HStack(spacing: 56) {
            steps.frame(maxWidth: 380).rise(0, shown)
            // One size for every step, so nothing beside it moves as they swap
            ZStack {
                VStack(spacing: 14) { right }
                    .id(controller.pairing.moment)
                    .transition(.swap(reduce))
            }
            .frame(width: 270, height: 380)
            .animation(Motion.spatial(reduce), value: controller.pairing.moment)
            .rise(1, shown)
        }
        .padding(.horizontal, 40)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .tint(SeamStyle.teal)
        .onAppear { shown = true }
        .onChange(of: controller.pairing.moment) { announce() }
    }

    /// The right side changed by itself, away from where VoiceOver may be reading.
    private func announce() {
        switch controller.pairing {
        case .confirm(let request): AccessibilityNotification.Announcement("Pair with \(request.deviceName)? Check your phone shows the same code.").post()
        case .paired(let name): AccessibilityNotification.Announcement("Paired with \(name)").post()
        default: break
        }
    }

    private var steps: some View {
        VStack(alignment: .leading, spacing: 20) {
            Image(nsImage: NSApp.applicationIconImage).resizable().frame(width: 56, height: 56).accessibilityHidden(true)
            VStack(alignment: .leading, spacing: 6) {
                Text("Pair your phone").font(.system(size: 24, weight: .bold)).accessibilityAddTraits(.isHeader)
                Text("Open Seam on your Android phone and scan this code. That's the whole setup.")
                    .font(.system(size: 14)).foregroundStyle(.secondary)
            }
            VStack(alignment: .leading, spacing: 14) {
                step(1, Text("Get **Seam** on your phone from [GitHub](https://github.com/aveterosystems/seam/releases/latest)"))
                step(2, Text("Tap **Scan code** and point the camera here"))
                step(3, Text("Check both screens show the same code, then pair"))
            }
            Label("Keys are made on this Mac and never leave it. No account, no password.", systemImage: "lock")
                .font(.caption).foregroundStyle(.secondary)
                .padding(.top, 14)
        }
        .fixedSize(horizontal: false, vertical: true)
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    private func step(_ n: Int, _ text: Text) -> some View {
        HStack(alignment: .firstTextBaseline, spacing: 12) {
            Text("\(n)")
                .font(.caption.weight(.semibold))
                .frame(width: 22, height: 20)
                .background(Capsule().fill(SeamStyle.teal.opacity(0.13)))
                .foregroundStyle(SeamStyle.tealInk)
            text
        }
    }

    /// While Tor isn't ready the phone can still pair on the same Wi‑Fi: say why Tor waits.
    private var torNote: String? {
        guard controller.torOn, controller.torState != .ready else { return nil }
        var tor = LinkInput.offline
        tor.lanAllowed = false
        tor.tor = controller.torState
        return Looks.link(tor).label
    }

    /// Pairing works over either path, and one is always on: a code can always show.
    @ViewBuilder private var right: some View {
        switch controller.pairing {
        case .idle: ComingCode { controller.startPairing() }
        case .waiting(let qr, let deadline): code(qr, deadline)
        case .confirm(let request), .confirming(let request):
            ConfirmView(controller: controller, request: request, readable: shielded, sending: controller.pairing.sending)
        case .paired(let name): PairedView(name: name) { controller.finishPairing() }
        case .expired: outcome("Codes work for 5 minutes. Show a new one to pair.")
        case .failed(let reason): outcome(reason)
        }
    }

    @ViewBuilder private func code(_ qr: String, _ deadline: PairingDeadline) -> some View {
        CodeFrame {
            if shielded, let image = QRCodeImage.make(qr) {
                Image(nsImage: image)
                    .interpolation(.none)
                    .resizable()
                    .accessibilityLabel("Pairing QR code")
            }
        }
        // Waiting, not wrong: the stitch's travelling grey dots (catalogue 10), never an amber warning
        VStack(spacing: 8) {
            Stitch(line: .dotted).frame(width: 120)
            TimelineView(.periodic(from: .now, by: 1)) { context in
                let left = Int(deadline.remaining(at: context.date))
                Text("Waiting for your phone · code expires in \(left / 60):\(String(format: "%02d", left % 60))")
                    .font(.caption.monospacedDigit()).foregroundStyle(.secondary)
            }
        }
        // Through Tor a fresh pairing can take minutes: say so up front, so a wait never reads as broken
        Text("Keep this open. Pairing can take a few minutes.").font(.caption).foregroundStyle(.secondary)
        if let torNote { Text(torNote).font(.caption).foregroundStyle(.secondary) }
    }

    private func outcome(_ text: String) -> some View {
        VStack(spacing: 14) {
            Text(text).multilineTextAlignment(.center).foregroundStyle(.secondary)
            Button("Show a new code") { controller.startPairing() }.buttonStyle(.borderedProminent).controlSize(.large)
        }
    }
}

/// The white card a QR code sits on in both themes: a camera needs the quiet edge.
private struct CodeFrame<Content: View>: View {
    @ViewBuilder let content: Content

    var body: some View {
        ZStack { content }
            .frame(width: 200, height: 200)
            .padding(14)
            .background(.white, in: RoundedRectangle(cornerRadius: 16))
            .overlay(RoundedRectangle(cornerRadius: 16).stroke(.black.opacity(0.09)))
    }
}

/// Between asking for a code and having one, a moment too short to say anything about. If none
/// comes, a button to ask again.
private struct ComingCode: View {
    let ask: () -> Void
    @State private var late = false

    var body: some View {
        CodeFrame {}.accessibilityHidden(true)
        Button("Show code", action: ask).controlSize(.large).opacity(late ? 1 : 0).disabled(!late).accessibilityHidden(!late)
            .task {
                try? await Task.sleep(for: .seconds(1.5))
                if !Task.isCancelled { late = true }
            }
    }
}

/// The safety code check, in the right column. Return and Escape (`WindowKeys`) both mean Cancel, and
/// Pair only takes a click once the code has been up for a moment (`PairArming`), so a keypress meant for something
/// else can't pair a phone the user never looked at (SR-2-23).
private struct ConfirmView: View {
    let controller: SeamController
    let request: PairingRequest
    /// The digits may be drawn: the window is out of screenshots.
    let readable: Bool
    let sending: Bool
    @State private var arming = PairArming()
    @State private var armed = false

    var body: some View {
        VStack(spacing: 14) {
            Text("Pair with \(request.deviceName)?").font(.headline).multilineTextAlignment(.center)
            VStack(spacing: 4) {
                Text("Code check").font(.caption).foregroundStyle(.tertiary)
                Text(readable ? request.safetyCode : "")
                    .font(.system(size: 26, weight: .medium, design: .monospaced))
                    .tracking(3)
                    .accessibilityLabel("Code \(readable ? request.safetyCode : "")")
            }
            Text("Check your phone shows the same code.").font(.caption).foregroundStyle(.secondary)
            HStack {
                // Cancel is the prominent, default button: Return cancels, and the look says so (SR-10-02)
                Button("Cancel", role: .cancel) { controller.refusePairing() }
                    .keyboardShortcut(.defaultAction)
                    .buttonStyle(.borderedProminent).controlSize(.large)
                    .disabled(sending)
                Button("Pair") { if arming.canPair(request, at: .now) { controller.confirmPairing() } }
                    .controlSize(.large)
                    .disabled(!armed || sending)
                if sending { ProgressView().controlSize(.small) }
            }
        }
        .task(id: readable ? request : nil) {
            armed = false
            guard let ready = arming.reading(readable ? request : nil, at: .now) else { return }
            try? await Task.sleep(until: ready, clock: .continuous)
            if !Task.isCancelled { armed = true }
        }
    }
}

/// It worked: the tick springs in, and 2 s later the window goes on to Messages (board M02).
private struct PairedView: View {
    let name: String
    let done: () -> Void
    @State private var landed = false
    @Environment(\.accessibilityReduceMotion) private var reduce

    var body: some View {
        VStack(spacing: 14) {
            Image(systemName: "checkmark")
                .font(.system(size: 26, weight: .semibold))
                .foregroundStyle(SeamStyle.onTeal)
                .frame(width: 56, height: 56)
                .background(Circle().fill(SeamStyle.teal))
                .scaleEffect(landed || reduce ? 1 : 0.3)
                .opacity(landed ? 1 : 0)
                .animation(Motion.spatial(reduce).delay(0.17), value: landed) // once the digits have gone
                .accessibilityHidden(true)
            Text("Paired with \(name)").font(.title3.weight(.semibold)).multilineTextAlignment(.center)
            Text("Opening Messages").font(.caption).foregroundStyle(.secondary)
        }
        .onAppear { landed = true }
        .task {
            try? await Task.sleep(for: .seconds(2))
            if !Task.isCancelled { done() }
        }
    }
}
