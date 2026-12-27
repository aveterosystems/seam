// SPDX-License-Identifier: AGPL-3.0-only
import AppKit
import QuickLook
import SeamCore
import SeamProtocol
import SeamSession
import SwiftUI

/// The Files tab: the phone's places beside the folder that's open, to look at a file or save a
/// copy. Nothing here changes a file on the phone.
struct FilesPane: View {
    let controller: SeamController
    /// The temporary copy Quick Look shows, and the transfer it came from.
    @State private var quickLook: URL?
    @State private var quickLooking: FileTransfer?
    @Environment(\.accessibilityReduceMotion) private var reduce

    private var files: FilesFeature { controller.files }

    var body: some View {
        let page = controller.filesPage
        HStack(spacing: 0) {
            FilesPlaces(files: files, dimmed: page.isNote)
            Divider()
            VStack(spacing: 0) {
                if !page.isNote { FilesHeader(files: files) }
                ZStack {
                    content(page)
                }
                .frame(maxWidth: .infinity, maxHeight: .infinity)
                .animation(Motion.ease(0.2), value: files.path)
                .animation(Motion.ease(0.2), value: page)
                FilesBar(controller: controller)
            }
        }
        .onAppear { files.paneShown() }
        .onDisappear {
            files.paneHidden()
            // Quick Look goes with the tab or the window: its copy must not stay on the disk
            if let t = quickLooking { files.done(t) }
            (quickLooking, quickLook) = (nil, nil)
        }
        // Back at this Mac, or the phone is: new photos show, and a yes on the phone is noticed
        .onReceive(NotificationCenter.default.publisher(for: NSWindow.didBecomeKeyNotification)) { n in
            if n.object as? NSWindow === NSApp.seamWindow { files.recheck() }
        }
        .onChange(of: controller.connected) { _, on in if on { files.recheck() } }
        .task(id: waitsForYes) { await watchForYes() }
        .onChange(of: files.transfers, initial: true) { openQuickLook() }
        .quickLookPreview($quickLook)
        .onChange(of: quickLook) { _, url in
            // Closed: its copy goes at once
            if url == nil, let t = quickLooking {
                quickLooking = nil
                files.done(t)
            }
        }
        .sheet(item: inViewer) { t in FileViewer(controller: controller, transfer: t) { files.done(t) } }
        .alert("This file is \(FilesLooks.size(large?.size ?? 0))", isPresented: .constant(large != nil), presenting: large) { t in
            Button("Get it") { files.getAnyway(t) }.keyboardShortcut(.defaultAction)
            Button("Wait for Same Wi‑Fi") { files.waitForWifi(t) }
            Button("Cancel", role: .cancel) { files.done(t) }
        } message: { _ in
            Text("It may be slow away from home. On the same Wi‑Fi it comes straight from your phone.")
        }
        .alert("Couldn't put “\(files.notWritten ?? "")” on this Mac", isPresented: Binding(get: { files.notWritten != nil }, set: { if !$0 { files.notWritten = nil } })) {
            Button("OK") {}
        } message: {
            Text("Check there's room on the disk and that you can write to that folder, then try again.")
        }
    }

    @ViewBuilder private func content(_ page: FilesPage) -> some View {
        switch page {
        case .folder:
            Group {
                if files.layout == .grid { FilesGrid(controller: controller) } else { FilesList(controller: controller) }
            }
            .id(files.path)
            .transition(.opacity)
        case .empty:
            EmptyPane(symbol: "folder", title: "Nothing in this folder",
                      detail: "Files saved to \(FilesLooks.title(files.path, places: files.places)) on \(controller.phoneName) show up here.")
                .transition(.opacity)
        case .loading:
            // Most folders are here in half a second: a spinner only for one that isn't
            ProgressView().controlSize(.small).modifier(Late()).accessibilityLabel("Getting this folder from \(controller.phoneName)")
        case .note(let note):
            EmptyPane(symbol: note.symbol, title: note.title, detail: note.detail, action: note.button.map { b in (b, { act(note.action) }) })
                .transition(.opacity)
        }
    }

    private func act(_ action: FilesNote.Action?) {
        switch action {
        case .ask: files.askOnPhone()
        case .again: files.again()
        case nil: break
        }
    }

    // MARK: Waiting for a yes on the phone

    private var waitsForYes: Bool { controller.connected && FilesLooks.rechecks(files.step) }

    /// The phone doesn't say when it's allowed, so it's asked every few seconds, for a few minutes.
    private func watchForYes() async {
        guard waitsForYes else { return }
        for _ in 0..<75 {
            try? await Task.sleep(for: .seconds(4))
            guard !Task.isCancelled else { return }
            files.recheck()
        }
    }

    // MARK: Files that are here

    private var opened: FileTransfer? { files.transfers.first { $0.purpose == .open && $0.step.openable } }

    /// The one Seam's own viewer shows.
    private var inViewer: Binding<FileTransfer?> {
        Binding(get: { opened.flatMap { t in t.step == .picture || t.step == .text ? t : nil } }, set: { if $0 == nil, let t = opened { files.done(t) } })
    }

    private var large: FileTransfer? { files.transfers.first { $0.step == .askFirst } }

    private func openQuickLook() {
        guard let t = opened, case .kept(let path) = t.step else {
            // Its file went (the phone forgotten, or Files off): nothing left to show
            if quickLooking != nil { (quickLooking, quickLook) = (nil, nil) }
            return
        }
        guard quickLooking?.id != t.id else { return }
        let url = URL(fileURLWithPath: path)
        guard FilesDisk.prepareForQuickLook(url) else {
            files.notWritten = t.name
            return files.done(t)
        }
        quickLooking = t
        quickLook = url
    }
}

extension FilesPage {
    /// A page of its own, with no folder to name.
    var isNote: Bool {
        if case .note = self { true } else { false }
    }
}

extension SeamController {
    var filesPage: FilesPage {
        FilesLooks.page(available: files.available, capabilities: phoneCapabilities, step: files.step, rows: files.rows.count,
                        connected: connected, paused: paused, asked: files.asked, phone: phoneName)
    }

    /// Asks where the copy goes, then brings it. The name is made safe first: it's the phone's word.
    func saveCopy(of row: FileRow?) {
        guard let row, !row.entry.folder, !files.saving(row.path), let url = FilesPanel.ask(fileNameHere(name: row.entry.name)) else { return }
        files.save(row, to: url)
    }

    /// ⌘S: a file is chosen in Files.
    var canSaveCopy: Bool {
        guard page == .tab(.files), filesPage == .folder, let row = files.selectedRow else { return false }
        return !row.entry.folder && !files.saving(row.path)
    }
}

@MainActor
enum FilesPanel {
    /// Only where the user picks, never a folder of Seam's choosing.
    static func ask(_ name: String) -> URL? {
        let panel = NSSavePanel()
        panel.nameFieldStringValue = name
        panel.canCreateDirectories = true
        panel.showsTagField = false
        return panel.runModal() == .OK ? panel.url : nil
    }
}

/// Fades in after half a second, so something quick never flashes.
private struct Late: ViewModifier {
    @State private var shown = false

    func body(content: Content) -> some View {
        content.opacity(shown ? 1 : 0).task {
            try? await Task.sleep(for: .milliseconds(500))
            withAnimation(Motion.fade) { shown = true }
        }
    }
}

/// The places on the left, always there: dimmed until the phone allows them.
private struct FilesPlaces: View {
    let files: FilesFeature
    let dimmed: Bool

    var body: some View {
        let here = FilesLooks.place(of: files.path, places: files.places)?.path
        VStack(alignment: .leading, spacing: 0) {
            List(selection: Binding<Seam_V1_FilePath?>(get: { dimmed ? nil : here }, set: { if let p = $0 { files.open(folder: p) } })) {
                Section("Places") { ForEach(entries.filter { !FilesLooks.isStorage($0.place) }, id: \.self, content: line) }
                Section("Storage") { ForEach(entries.filter { FilesLooks.isStorage($0.place) }, id: \.self, content: line) }
            }
            .listStyle(.sidebar)
            .scrollContentBackground(.hidden)
            .disabled(files.places.isEmpty)
            .opacity(dimmed ? 0.45 : 1)
            .accessibilityLabel("Places on your phone")
            Text("Look and save only. Nothing on your phone changes.")
                .font(.caption).foregroundStyle(.secondary)
                .fixedSize(horizontal: false, vertical: true)
                .padding(EdgeInsets(top: 8, leading: 18, bottom: 14, trailing: 14))
        }
        .frame(width: 200)
        .background(SeamStyle.Win.side)
    }

    /// What the phone listed; until then, the places every phone has.
    private var entries: [Seam_V1_FileEntry] {
        files.places.isEmpty ? FilesLooks.usualPlaces.map { p in .with { $0.place = p } } : files.places.map(\.entry)
    }

    private func line(_ e: Seam_V1_FileEntry) -> some View {
        Label(FilesLooks.placeName(e.place, e.name), systemImage: FilesLooks.placeSymbol(e.place))
            .lineLimit(1)
            .tag(e.path)
    }
}

/// The folder's name, how much is in it, the way back up, and how it's shown.
private struct FilesHeader: View {
    let files: FilesFeature

    var body: some View {
        HStack(spacing: 8) {
            if let parent = files.parent {
                Button { files.up() } label: { Text(FilesLooks.title(parent, places: files.places)).lineLimit(1) }
                    .buttonStyle(.plain).foregroundStyle(.secondary)
                    .help("Up a folder (⌘↑)")
                Image(systemName: "chevron.right").font(.caption.weight(.semibold)).foregroundStyle(.tertiary).accessibilityHidden(true)
            }
            Text(FilesLooks.title(files.path, places: files.places)).font(.headline).lineLimit(1).truncationMode(.middle)
                .accessibilityAddTraits(.isHeader)
            if files.step == .ready {
                Text(FilesLooks.count(files.total)).font(.callout.monospacedDigit()).foregroundStyle(.secondary).fixedSize()
                    .transition(.opacity)
            }
            Spacer(minLength: 12)
            // A list's headings sort it
            if files.layout == .grid {
                Menu(FilesLooks.orderWord(files.order)) {
                    Picker("Sort by", selection: Binding(get: { files.order }, set: { files.sort($0) })) {
                        ForEach([FileOrder.newest, .name, .size], id: \.self) { Text(FilesLooks.orderWord($0)).tag($0) }
                    }
                    .pickerStyle(.inline)
                }
                .menuStyle(.borderlessButton).fixedSize()
                .accessibilityLabel("Sort by").accessibilityValue(FilesLooks.orderWord(files.order))
            }
            Picker("View", selection: Binding(get: { files.layout }, set: { files.layout = $0 })) {
                Image(systemName: "square.grid.2x2").accessibilityLabel("Grid").tag(FileLayout.grid)
                Image(systemName: "list.bullet").accessibilityLabel("List").tag(FileLayout.list)
            }
            .pickerStyle(.segmented).labelsHidden().fixedSize()
            .help("Grid or list")
        }
        .font(.body)
        .padding(.horizontal, 20)
        .frame(height: 44)
        .overlay(alignment: .bottom) { Divider() }
        .animation(Motion.fade, value: files.step == .ready)
    }
}
