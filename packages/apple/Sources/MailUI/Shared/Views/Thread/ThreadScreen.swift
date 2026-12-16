import QuickLook
import SwiftUI

/// A thread: its subject, its labels, who is in it, and its messages stacked as cards; the
/// earlier ones folded to a line, as Newton showed them, and a long run of them tucked into one
/// line with their count, as Gmail does. It opens on the first unread message.
/// On a wide Mac window a sender clicked is shown beside it, and stays while their threads are
/// opened from there. On iOS the threads beside the open one are drawn too, ahead of a swipe to
/// them; they leave the open one's place in the store alone.
struct ThreadScreen: View {
    @Environment(MailStore.self) private var store
    let conversation: Conversation
    /// Told whether it is scrolled off its top.
    var scrolled: (Bool) -> Void = { _ in }
    /// A sender clicked, shown in the pane beside the thread; it outlives the thread.
    @State private var paneEmail: String?
    @State private var sheetEmail: String?
    @State private var preview: URL?
    /// Copies of attachments, while the user picks where to save them.
    @State private var saving: [URL] = []
    /// The tucked messages were asked for.
    @State private var showsTucked = false

    var body: some View {
        GeometryReader { window in
            HStack(spacing: 0) {
                thread(size: window.size)
                if showsPane(width: window.size.width), let email = paneEmail {
                    Rule(vertical: true)
                    PersonView(email: email, openThread: store.open)
                        .overlay(alignment: .topTrailing) {
                            IconButton(symbol: .x, help: "Close", circled: false, floating: true) { paneEmail = nil }.padding(Space.m)
                        }
                        .frame(width: 280)
                }
            }
            .onChange(of: sheetEmail) { _, email in
                // Where the pane is shown, a sender opens in it rather than in a sheet.
                guard let email, showsPane(width: window.size.width) else { return }
                paneEmail = email
                sheetEmail = nil
            }
        }
        .background(Tokens.background.color)
        .onChange(of: conversation.id) { showsTucked = false }
        .quickLookPreview($preview)
        .fileMover(isPresented: Binding(get: { !saving.isEmpty }, set: { if !$0 { saving = [] } }), files: saving) { result in
            guard case .failure(let error) = result else { return }
            store.show(error.localizedDescription)
        }
        .sheet(isPresented: Binding(get: { sheetEmail != nil }, set: { if !$0 { sheetEmail = nil } })) {
            Sheet(title: "Contact") {
                PersonView(email: sheetEmail ?? "", closeSheet: { sheetEmail = nil }) { thread in
                    sheetEmail = nil
                    #if os(macOS)
                    store.open(thread)
                    #else
                    store.show(thread: thread)
                    #endif
                }
            }
            .environment(store)
        }
    }

    private func showsPane(width: CGFloat) -> Bool {
        #if os(macOS)
        width >= 1100
        #else
        false
        #endif
    }

    /// Whether this is the open thread, not one drawn beside it.
    private var live: Bool { store.conversation?.id == conversation.id }

    /// The message it opens on: the first unread one.
    private var firstUnread: String? { conversation.messages.first(where: \.unread)?.id }

    private static let top = "top"

    /// Where a message is scrolled to: the first one is the thread's top, so its subject shows.
    private func anchor(_ message: String) -> String {
        message == conversation.messages.first?.id ? Self.top : message
    }

    /// Narrower beside the list, where the card can't grow to its width.
    private func cardInset(width: CGFloat) -> CGFloat {
        #if os(macOS)
        guard store.besideList, width < Theme.cardWidth else { return Theme.cardInset }
        return Theme.cardInsetNarrow
        #else
        return Theme.cardInset
        #endif
    }

    private func thread(size: CGSize) -> some View {
        // Read as the view is made: its scroll view may report its first layout before it appears.
        let offset = live ? store.threadOffset : nil
        let id = conversation.id
        return ScrollViewReader { proxy in
            ScrollView {
                page(inset: cardInset(width: size.width))
                    .padding(Theme.cardMargin)
                    .frame(maxWidth: .infinity, minHeight: size.height, alignment: .top)
                    .id(Self.top)
                    #if os(macOS)
                    // The page around the card: a click there closes the thread, as Newton's did.
                    .background {
                        Tokens.background.color.onTapGesture {
                            guard !store.besideList else { return }
                            store.close()
                        }
                    }
                    #endif
                    .background(ScrollKept(restore: offset ?? 0) { [store] scrolled in
                        guard store.conversation?.id == id else { return }
                        store.noteThreadScroll(scrolled)
                    })
            }
            #if os(iOS)
            .onScrollGeometryChange(for: Bool.self, of: { $0.contentOffset.y + $0.contentInsets.top > 0.5 }) { _, down in scrolled(down) }
            #endif
            .onAppear {
                // The message it was left on, else the first unread one; where it was scrolled to,
                // the top too, wins over both.
                let kept = live ? store.focusedMessage.flatMap { id in conversation.messages.contains { $0.id == id } ? id : nil } : nil
                let target = kept ?? firstUnread
                if live { store.focusedMessage = target }
                guard let target, offset == nil else { return }
                DispatchQueue.main.async { proxy.scrollTo(anchor(target), anchor: .top) }
            }
            .onChange(of: live) { _, live in
                guard live else { return }
                store.focusedMessage = firstUnread
            }
            .onChange(of: store.focusedMessage) { _, id in
                guard live, let id else { return }
                withAnimation(.easeOut(duration: 0.2)) { proxy.scrollTo(anchor(id), anchor: .top) }
            }
        }
        .id(id)
    }

    private func page(inset: CGFloat) -> some View {
        VStack(alignment: .leading, spacing: 0) {
            header
            let tucked = tucked
            ForEach(conversation.messages) { message in
                if let count = tucked.starts[message.id] {
                    FoldedCount(count: count) { showsTucked = true }
                    Rule(color: Theme.cardRule)
                } else if !tucked.ids.contains(message.id) {
                    let folded = store.isFolded(message)
                    MessageCard(
                        message: message, folded: folded,
                        toggle: { store.toggleFold(message) },
                        showPerson: { email in sheetEmail = email },
                        reply: { kind in store.reply(kind, to: conversation.id, message: message.id) },
                        open: { index in open(message, index) },
                        save: { indices in save(message, indices) }
                    )
                    .id(message.id)
                    if message.id != conversation.messages.last?.id {
                        Rule(color: Theme.cardRule)
                    }
                }
            }
            if let draft = conversation.draftId {
                draftCard(draft)
            }
            replies
        }
        .padding(.horizontal, inset)
        .padding(.vertical, Space.xxl)
        .frame(maxWidth: Theme.cardWidth)
        .pageCard()
    }

    /// The messages tucked into one line: of a run of at least five folded ones, all but its first
    /// and its last two. `starts` has the count where each tucked run starts.
    private var tucked: (ids: Set<String>, starts: [String: Int]) {
        guard !showsTucked else { return ([], [:]) }
        var ids: Set<String> = []
        var starts: [String: Int] = [:]
        var run: [MessageItem] = []
        for message in conversation.messages.map(Optional.some) + [nil] {
            if let message, store.isFolded(message) {
                run.append(message)
                continue
            }
            if run.count >= 5 {
                let middle = run[1..<(run.count - 2)]
                ids.formUnion(middle.map(\.id))
                starts[middle[middle.startIndex].id] = middle.count
            }
            run = []
        }
        return (ids, starts)
    }

    private var header: some View {
        VStack(alignment: .leading, spacing: Space.s + 2) {
            HStack(alignment: .top, spacing: Space.m) {
                VStack(alignment: .leading, spacing: Space.xs) {
                    Text(conversation.subject).textStyle(.title).textSelection(.enabled)
                    NameLine(names: conversation.participants) { email in sheetEmail = email }
                }
                Spacer(minLength: 0)
                StarButton(starred: conversation.starred) { store.toggleStar(conversation.id) }
            }
            if !conversation.labels.isEmpty || conversation.muted || conversation.unsubscribe {
                HStack(alignment: .center, spacing: Space.m) {
                    FlowLayout {
                        ForEach(conversation.labels) { label in Chip(title: label.name, symbol: .tag) }
                        if conversation.muted {
                            Chip(title: "Muted", symbol: .bellOff, help: "New mail in this thread stays out of the inbox")
                        }
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                    if conversation.unsubscribe {
                        ActionButton(title: "Unsubscribe", symbol: .mailX, variant: .ghost) { store.act(.unsubscribe, on: [conversation.id]) }
                            .padding(.trailing, -Theme.buttonGap / 2)
                    }
                }
            }
            if conversation.messages.contains(where: \.blockedImages) {
                Notice(text: "Images from the sender were left out.", action: "Load images", perform: store.showImages)
            }
        }
        .padding(.bottom, Space.xl)
    }

    /// The reply the user started and didn't send.
    private func draftCard(_ id: String) -> some View {
        VStack(spacing: 0) {
            Rule(color: Theme.cardRule)
            HStack(spacing: Space.m) {
                Image(.pencil, size: 14).foregroundStyle(Tokens.destructive.color)
                Text("Draft").textStyle(.subheading, color: Tokens.destructive.color)
                Text("A reply you started").textStyle(.label, color: Tokens.mutedStrongerForeground.color)
                Spacer(minLength: Space.s)
                ActionButton(title: "Open", variant: .outline) { store.openDraft(id) }
            }
            .padding(.vertical, Space.l)
        }
    }

    private var replies: some View {
        HStack(spacing: 0) {
            IconButton(symbol: .replyAll, help: "Reply all") { store.reply(.replyAll, to: conversation.id) }
            IconButton(symbol: .reply, help: "Reply") { store.reply(.reply, to: conversation.id) }
            IconButton(symbol: .forward, help: "Forward") { store.reply(.forward, to: conversation.id) }
        }
        // The first circle lines up with the messages; its hit area reaches past them.
        .padding(.leading, -Theme.buttonGap / 2)
        .padding(.top, Space.xl + 2)
    }

    private func open(_ message: MessageItem, _ index: Int) {
        Task {
            guard let file = await store.openAttachment(message: message.id, index: index) else { return }
            preview = file
            await AttachmentPreviews.shared.load(message: message.id, index: index, file: file)
        }
    }

    private func save(_ message: MessageItem, _ indices: [Int]) {
        Task {
            var copies: [URL] = []
            for index in indices {
                guard let file = await store.openAttachment(message: message.id, index: index) else { return }
                do {
                    copies.append(try await Self.copy(file, named: message.attachments[index].name))
                } catch {
                    store.show(error.localizedDescription)
                    return
                }
            }
            saving = copies
        }
    }

    /// A copy to hand to the save panel, which moves it: the downloaded file stays where it is.
    private static func copy(_ file: URL, named name: String) async throws -> URL {
        try await Task.detached(priority: .userInitiated) {
            let folder = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString, isDirectory: true)
            try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
            let copy = folder.appendingPathComponent(name.isEmpty ? file.lastPathComponent : name)
            try FileManager.default.copyItem(at: file, to: copy)
            return copy
        }.value
    }
}

/// One message of a thread. Its sender opens the person, its "to" line its details, as Gmail's
/// does; its files open in Quick Look.
struct MessageCard: View {
    @Environment(MailStore.self) private var store
    @Environment(\.colorScheme) private var colorScheme
    let message: MessageItem
    let folded: Bool
    /// Folds it to its line, or unfolds it.
    let toggle: () -> Void
    let showPerson: (String) -> Void
    let reply: (ReplyKind) -> Void
    let open: (Int) -> Void
    let save: ([Int]) -> Void
    @State private var showsDetails = false

    var body: some View {
        VStack(alignment: .leading, spacing: Space.m) {
            // A click on a message's line unfolds it, or folds it again, as in Gmail.
            LineButton(action: toggle) { hovered in
                HStack(alignment: .center, spacing: Space.m) {
                    sender(hovered: hovered)
                    Spacer(minLength: Space.s)
                    if !message.attachments.isEmpty {
                        Image(.paperclip, size: 13).foregroundStyle(Tokens.mutedStrongerForeground.color)
                    }
                    Text(message.date).textStyle(.caption)
                    if !folded {
                        actions
                    }
                }
                .padding(.top, Space.l)
                .padding(.bottom, folded ? Space.l : 0)
            }
            if !folded, showsDetails {
                details.padding(.leading, bodyIndent)
            }
            if !folded {
                Group {
                    if let html = message.html {
                        MessageWebView(message: message.id, html: html, shape: message.shape, original: original, kept: store.bodyHeights[message.id])
                    } else if message.failed {
                        Text("This message couldn't be loaded. Open the conversation again to retry.")
                            .textStyle(.body, color: Tokens.mutedStrongerForeground.color)
                    } else {
                        BodyPlaceholder(shape: message.shape)
                    }
                }
                .padding(.leading, bodyIndent)
                if !message.attachments.isEmpty {
                    attachments.padding(.leading, bodyIndent)
                }
            }
        }
        .padding(.bottom, folded ? 0 : Space.l)
    }

    /// Who sent it, their name lit while the line is hovered. Open, the avatar and the name open
    /// the person, the address follows the name, and the "to" line shows the details.
    @ViewBuilder private func sender(hovered: Bool) -> some View {
        let avatar = Avatar(initials: message.initials, email: message.fromEmail, size: Theme.messageAvatar)
        if folded {
            HStack(alignment: .center, spacing: Space.m) {
                avatar
                VStack(alignment: .leading, spacing: 2) {
                    Text(message.fromName).textStyle(.body, color: nameColor(hovered: hovered)).lineLimit(1)
                    Text(message.snippet).textStyle(.caption).lineLimit(1)
                }
            }
        } else {
            HStack(alignment: .center, spacing: Space.m) {
                PlainButton(help: message.fromEmail, round: true, flush: true) { showPerson(message.fromEmail) } label: { avatar }
                VStack(alignment: .leading, spacing: 2) {
                    HStack(alignment: .firstTextBaseline, spacing: Space.xs) {
                        PlainButton(help: message.fromEmail, flush: true) { showPerson(message.fromEmail) } label: {
                            Text(message.fromName).textStyle(.subheading, color: nameColor(hovered: hovered)).lineLimit(1)
                        }
                        if message.fromName != message.fromEmail {
                            Text(message.fromEmail).textStyle(.caption).lineLimit(1)
                        }
                    }
                    // The same view open and closed, only its chevron turned, so it never moves.
                    PlainButton(help: showsDetails ? "Hide details" : "Show details", flush: true, action: toggleDetails) {
                        HStack(spacing: Space.xxs) {
                            Text(message.to).textStyle(.caption).lineLimit(1)
                            Image(.chevronDown, size: 12)
                                .foregroundStyle(Tokens.mutedStrongerForeground.color)
                                .rotationEffect(.degrees(showsDetails ? 180 : 0))
                        }
                    }
                }
            }
        }
    }

    /// Opens or closes the details at once, with nothing animated.
    private func toggleDetails() {
        var instant = Transaction()
        instant.disablesAnimations = true
        withTransaction(instant) { showsDetails.toggle() }
    }

    /// Who it is from and to with their whole addresses, and when it was sent.
    private var details: some View {
        Grid(alignment: .leadingFirstTextBaseline, horizontalSpacing: Space.m, verticalSpacing: Space.xxs) {
            ForEach(message.details, id: \.label) { row in
                GridRow {
                    Text(row.label).textStyle(.caption, color: Tokens.mutedStrongerForeground.color).gridColumnAlignment(.trailing)
                    if row.people.isEmpty {
                        Text(row.text).textStyle(.caption, color: Tokens.foreground.color).textSelection(.enabled)
                    } else {
                        NameLine(names: row.people, style: .caption, color: Tokens.foreground.color, addresses: true, open: showPerson)
                    }
                }
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(.vertical, Space.xs)
    }

    private func nameColor(hovered: Bool) -> Color {
        if folded { return hovered ? Tokens.foreground.color : Tokens.mutedStrongerForeground.color }
        return hovered ? Tokens.emphasizedForeground.color : Tokens.foreground.color
    }

    /// Answering this message, not only the thread's last: a long thread needn't be scrolled to its end.
    private var actions: some View {
        IconMenu(symbol: .ellipsis, help: "More", circled: false) {
            Button { reply(.reply) } label: { Label { Text("Reply") } icon: { Image(.reply, size: 15) } }
            Button { reply(.replyAll) } label: { Label { Text("Reply all") } icon: { Image(.replyAll, size: 15) } }
            Button { reply(.forward) } label: { Label { Text("Forward") } icon: { Image(.forward, size: 15) } }
            if canShowOriginal {
                Divider()
                Button { store.toggleOriginal(message.id) } label: {
                    Label { Text(original ? "Show in dark mode" : "Show original colors") } icon: { Image(original ? .moon : .sun, size: 15) }
                }
            }
        }
        // The icon lines up with the card's edge; its hit area reaches past it.
        .padding(.trailing, -Theme.buttonGap / 2)
    }

    /// On the Mac the body lines up with the name beside the avatar; a phone has no width to spare.
    private var bodyIndent: CGFloat {
        #if os(macOS)
        46
        #else
        0
        #endif
    }

    private var original: Bool { store.originalMessages.contains(message.id) }

    /// Designed mail, turned dark, can be shown as its sender made it.
    private var canShowOriginal: Bool {
        !folded && message.designed && message.html != nil && colorScheme == .dark && store.darkMail
    }

    /// The files under the message, as Gmail shows them: their count, Save all, and a card each.
    private var attachments: some View {
        let count = message.attachments.count
        return VStack(alignment: .leading, spacing: Space.s) {
            HStack(spacing: Space.s) {
                Text(count == 1 ? "1 attachment" : "\(count) attachments").textStyle(.caption)
                Spacer(minLength: 0)
                if count > 1 {
                    ActionButton(title: "Save all", symbol: .download, variant: .ghost, size: .small) { save(Array(0..<count)) }
                        .padding(.trailing, -Theme.buttonGap / 2)
                }
            }
            #if os(macOS)
            FlowLayout(spacing: Space.s) { cards.frame(width: Theme.attachmentWidth) }
            #else
            LazyVGrid(columns: [GridItem(.flexible(), spacing: Space.s), GridItem(.flexible())], alignment: .leading, spacing: Space.s) { cards }
            #endif
        }
        .padding(.top, Space.xs)
    }

    private var cards: some View {
        ForEach(Array(message.attachments.enumerated()), id: \.offset) { index, attachment in
            AttachmentCard(
                name: attachment.name, mime: attachment.mime, size: attachment.size,
                preview: AttachmentPreviews.shared.previews[AttachmentPreviews.key(message.id, index)],
                pending: store.downloading.contains("\(message.id)/\(index)"),
                action: { open(index) }
            )
            .contextMenu {
                Button("Open") { open(index) }
                Button("Save") { save([index]) }
            }
            .task { await AttachmentPreviews.shared.load(message: message.id, index: index, attachment: attachment) }
        }
    }
}
