import SwiftUI

/// How tall a control is. Nothing clickable is under `small`; `regular` is the desktop's usual.
enum ControlSize {
    case small, regular, large

    var height: CGFloat {
        switch self {
        case .small: 28
        case .regular: 36
        case .large: 44
        }
    }

    var icon: CGFloat {
        switch self {
        case .small: 13
        case .regular: 15
        case .large: 17
        }
    }

    var text: TextStyle {
        switch self {
        case .small: .labelStrong
        case .regular: .labelStrong
        case .large: .bodyStrong
        }
    }
}

/// A control's face, handed up for a settings row to line it up: how tall it is, and how far
/// inside the control's hit area it is drawn (half of `Theme.buttonGap` for a button).
struct ControlFace: Equatable {
    let height: CGFloat
    let inset: CGFloat
}

/// The face of the last control in a view.
struct ControlFaceKey: PreferenceKey {
    static let defaultValue: ControlFace? = nil

    static func reduce(value: inout ControlFace?, nextValue: () -> ControlFace?) {
        value = nextValue() ?? value
    }
}

extension View {
    /// Tells a settings row the control's face is `height` tall and `inset` inside its hit area.
    func controlFace(_ height: CGFloat, inset: CGFloat = Theme.buttonGap / 2) -> some View {
        preference(key: ControlFaceKey.self, value: ControlFace(height: height * Platform.scale, inset: inset))
    }
}

private struct HoveredKey: EnvironmentKey {
    static let defaultValue = false
}

extension EnvironmentValues {
    /// Whether the pointer is over the button the view is the face of.
    var hovered: Bool {
        get { self[HoveredKey.self] }
        set { self[HoveredKey.self] = newValue }
    }

    /// What a small control hovers in, so that it shows on what it sits on: the page, the card
    /// that fills it, a settings card or a popover.
    var controlHover: ThemeColor {
        if onPopover { return Tokens.popoverAccentStronger }
        if onCard { return Theme.cardAccentStronger }
        if onFormCard { return Tokens.cardAccent }
        return Tokens.backgroundAccent
    }
}

/// How every button answers the pointer and being disabled, so none does it a way of its own.
/// The face reads `hovered` from the environment and lights up at once: the system would
/// animate the hover otherwise. Pressed is hovered, so a touch shows what a pointer would.
struct PressStyle: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        Pressed(configuration: configuration)
    }

    private struct Pressed: View {
        let configuration: Configuration
        @Environment(\.isEnabled) private var enabled
        @State private var hovering = false

        var body: some View {
            configuration.label
                .environment(\.hovered, (hovering || configuration.isPressed) && enabled)
                .opacity(Opacity.disabled, when: !enabled)
                .onHover { over in
                    var atOnce = Transaction()
                    atOnce.disablesAnimations = true
                    withTransaction(atOnce) { hovering = over }
                }
        }
    }
}

extension ButtonStyle where Self == PressStyle {
    static var press: PressStyle { PressStyle() }
}

/// The icon of a button, or the spinner in its place while the button is pending.
struct ButtonIcon: View {
    var symbol: Symbol?
    var pending = false
    var size: CGFloat = 15
    var tint: Color

    var body: some View {
        if pending {
            Spinner(size: size, tint: tint)
        } else if let symbol {
            Image(symbol, size: size).foregroundStyle(tint)
        }
    }
}

/// A button with words. `primary` is filled, `success` filled in green for what finishes a
/// thing done (Restart after an update), `outline` is Newton's pill (Compose), `ghost` is
/// words alone, `destructive` a pill in red. `pending` shows the spinner where the icon goes
/// and ignores clicks until it is over. `iconOnly` is the same button shrunk to its icon in a
/// circle, with the title as its tooltip. Half of `Theme.buttonGap` on each side keeps it off
/// its neighbours while the hit areas touch.
struct ActionButton: View {
    enum Variant {
        case primary, success, outline, ghost, destructive
    }

    let title: String
    var symbol: Symbol?
    var variant: Variant = .outline
    var size: ControlSize = .regular
    var pending = false
    var wide = false
    var iconOnly = false
    let action: () -> Void

    @ViewBuilder var body: some View {
        let button = Button(action: { if !pending { action() } }) {
            Face(title: title, symbol: symbol, variant: variant, size: size, pending: pending, wide: wide, iconOnly: iconOnly)
        }
        .buttonStyle(.press)
        .controlFace(size.height)
        if iconOnly {
            button.help(title).accessibilityLabel(title)
        } else {
            button
        }
    }

    fileprivate struct Face: View {
        static let iconBearing: CGFloat = 3

        let title: String
        let symbol: Symbol?
        let variant: Variant
        let size: ControlSize
        let pending: Bool
        let wide: Bool
        var iconOnly = false
        var chevron = false
        @Environment(\.hovered) private var hovered
        @Environment(\.controlHover) private var hoverFill

        var body: some View {
            content
                .frame(maxWidth: wide && !iconOnly ? .infinity : nil)
                .padding(.horizontal, iconOnly ? 0 : (size.height / 2) * Platform.scale)
                .frame(width: iconOnly ? size.height * Platform.scale : nil, height: size.height * Platform.scale)
                .background(Capsule().fill(background))
            .overlay(Capsule().strokeBorder(border, lineWidth: Theme.hairline))
                .padding(.horizontal, Theme.buttonGap / 2)
                .contentShape(Rectangle())
        }

        @ViewBuilder private var content: some View {
            if iconOnly {
                ButtonIcon(symbol: symbol, pending: pending, size: size.icon - 1, tint: foreground)
            } else {
                HStack(spacing: Space.xs) {
                    ButtonIcon(symbol: symbol, pending: pending, size: size.icon - 1, tint: foreground)
                        // An icon's glyph sits inside room of its own, which reads as more space than
                        // the words have on their side.
                        .padding(.leading, symbol != nil || pending ? -Self.iconBearing : 0)
                    Text(title).textStyle(size.text, color: foreground).lineLimit(1).fixedSize()
                    if chevron {
                        Image(.chevronDown, size: size.icon - 1).foregroundStyle(foreground)
                            .padding(.trailing, -Self.iconBearing)
                    }
                }
            }
        }

        private var foreground: Color {
            switch variant {
            case .primary: Tokens.primaryForeground.color
            case .success: Tokens.successForeground.color
            case .outline: Tokens.primary.color
            case .ghost: hovered ? Tokens.foreground.color : Tokens.mutedForeground.color
            case .destructive: Tokens.destructive.color
            }
        }

        private var background: Color {
            switch variant {
            case .primary: hovered ? Tokens.primary.opacity(Opacity.lit).color : Tokens.primary.color
            case .success: hovered ? Tokens.success.opacity(Opacity.lit).color : Tokens.success.color
            case .outline: hovered ? Tokens.primary.opacity(Opacity.colorTint).color : .clear
            case .destructive: hovered ? Tokens.destructive.opacity(Opacity.colorTint).color : .clear
            case .ghost: hovered ? hoverFill.color : .clear
            }
        }

        private var border: Color {
            switch variant {
            case .primary, .success, .ghost: .clear
            case .outline: Tokens.primary.opacity(Opacity.colorBorder).color
            case .destructive: Tokens.destructive.opacity(Opacity.colorBorder).color
            }
        }
    }
}

/// A button with words, like `ActionButton`, that opens a menu.
struct ActionMenu<Content: View>: View {
    let title: String
    var symbol: Symbol?
    var variant: ActionButton.Variant = .outline
    var size: ControlSize = .regular
    @ViewBuilder let content: Content

    var body: some View {
        Menu {
            content
        } label: {
            ActionButton.Face(title: title, symbol: symbol, variant: variant, size: size, pending: false, wide: false)
        }
        .menuStyle(.button)
        .buttonStyle(.press)
        .menuIndicator(.hidden)
        .menuTint()
        .fixedSize()
        .controlFace(size.height)
    }
}

/// One of a few choices, as a button with a chevron that opens them: the theme, the undo delay.
struct ChoiceMenu<Option: Hashable>: View {
    let options: [Option]
    @Binding var selection: Option
    var size: ControlSize = .regular
    let title: (Option) -> String

    var body: some View {
        Menu {
            Picker(selection: $selection) {
                ForEach(options, id: \.self) { Text(title($0)).tag($0) }
            } label: {
                EmptyView()
            }
            .pickerStyle(.inline)
        } label: {
            ActionButton.Face(title: title(selection), symbol: nil, variant: .outline, size: size, pending: false, wide: false, chevron: true)
        }
        .menuStyle(.button)
        .buttonStyle(.press)
        .menuIndicator(.hidden)
        .menuTint()
        .fixedSize()
        .controlFace(size.height)
    }
}

/// An icon in a thin circle, as Newton's toolbars drew them. `active` is lit in the primary
/// colour: a reminder set, a filter on. `quiet` is drawn fainter, for a control that should
/// not call for attention; `strong` in the foreground's colour, for an icon on a bar.
struct IconButton: View {
    let symbol: Symbol
    var help: String
    var size: ControlSize = .regular
    var active = false
    var circled = true
    var quiet = false
    var strong = false
    var pending = false
    var floating = false
    let action: () -> Void

    var body: some View {
        Button(action: { if !pending { action() } }) {
            IconCircle(
                symbol: symbol, size: size, active: active, circled: circled, quiet: quiet, strong: strong, pending: pending,
                floating: floating
            )
        }
        .buttonStyle(.press)
        .controlFace(size.height)
        .help(help)
        .accessibilityLabel(help)
    }
}

/// An icon in a thin circle, like `IconButton`, that opens a menu.
struct IconMenu<Content: View>: View {
    let symbol: Symbol
    var help: String
    var size: ControlSize = .regular
    var circled = true
    var strong = false
    @ViewBuilder let content: Content

    var body: some View {
        Menu {
            content
        } label: {
            IconCircle(symbol: symbol, size: size, circled: circled, strong: strong)
        }
        .menuStyle(.button)
        .buttonStyle(.press)
        .menuIndicator(.hidden)
        .menuTint()
        .fixedSize()
        .controlFace(size.height)
        .help(help)
        .accessibilityLabel(help)
    }
}

/// The face of an icon button and an icon menu, with half of `Theme.buttonGap` on each side.
struct IconCircle: View {
    let symbol: Symbol
    var size: ControlSize = .regular
    var active = false
    var circled = true
    var quiet = false
    var strong = false
    var pending = false
    /// Over content that scrolls under it, so filled with the background.
    var floating = false
    @Environment(\.hovered) private var hovered
    @Environment(\.onCard) private var onCard
    @Environment(\.onGlass) private var onGlass
    @Environment(\.controlHover) private var hoverFill

    var body: some View {
        ButtonIcon(symbol: symbol, pending: pending, size: size.icon, tint: tint)
            .frame(width: size.height * Platform.scale, height: size.height * Platform.scale)
            .background(Circle().fill(fill))
            .overlay(Circle().strokeBorder(circled ? (onCard ? Theme.cardRule : Tokens.border).color : .clear, lineWidth: Theme.hairline))
            .padding(.horizontal, Theme.buttonGap / 2)
            .contentShape(Rectangle())
    }

    private var fill: Color {
        // The glass answers a press itself.
        if hovered && !onGlass { return hoverFill.color }
        return floating ? Tokens.background.color : .clear
    }

    private var tint: Color {
        if active { return Tokens.primary.color }
        if quiet { return hovered ? Tokens.mutedForeground.color : Tokens.mutedStrongerForeground.color }
        if strong { return Tokens.foreground.color }
        return hovered ? Tokens.foreground.color : Tokens.mutedForeground.color
    }
}

/// A button that is only its content: a star, a sender's name, a word in a toast. For what no
/// other button fits; it still hovers, presses and disables as they do, and is never under
/// the smallest control in height. `tint` is the colour it hovers in, as a wash of it; `round`
/// hovers in a circle, for a round face. `flush` is clicked with room all round and is pulled
/// out by it, so its content stays where it would be, and its wash hugs the words: a name.
struct PlainButton<Label: View>: View {
    var help: String?
    var tint: ThemeColor?
    var round = false
    var flush = false
    let action: () -> Void
    @ViewBuilder let label: Label

    @ViewBuilder var body: some View {
        let button = Button(action: action) { Face(label: label, tint: tint, round: round, flush: flush) }.buttonStyle(.press)
        if let help {
            button.help(help).accessibilityLabel(help)
        } else {
            button
        }
    }

    private struct Face: View {
        let label: Label
        let tint: ThemeColor?
        let round: Bool
        let flush: Bool
        @Environment(\.hovered) private var hovered
        @Environment(\.controlHover) private var hoverFill

        @ViewBuilder var body: some View {
            if flush {
                // The wash hugs the words; the hit area keeps the room all round.
                label
                    .padding(.horizontal, Space.xs)
                    .padding(.vertical, Space.xxs / 2)
                    .background { wash.fill(hovered ? fill : .clear) }
                    .padding(.vertical, Space.xs - Space.xxs / 2)
                    .frame(minHeight: ControlSize.small.height)
                    .contentShape(Rectangle())
                    .padding(-Space.xs)
            } else {
                label
                    .padding(.horizontal, Space.xxs)
                    .frame(minWidth: ControlSize.small.height, minHeight: ControlSize.small.height)
                    .background { wash.fill(hovered ? fill : .clear) }
                    .contentShape(Rectangle())
            }
        }

        private var wash: AnyShape {
            if round { return AnyShape(Circle()) }
            return AnyShape(RoundedRectangle(cornerRadius: Radius.sm))
        }

        private var fill: Color {
            guard let tint else { return hoverFill.color }
            return tint.opacity(Opacity.colorTint).color
        }
    }
}

/// A line clicked as a whole, as a message's line in a thread: no fill of its own, its words
/// light up as `FoldedCount`'s do, `label` told whether it is hovered. Buttons on it take their
/// own clicks.
struct LineButton<Label: View>: View {
    let action: () -> Void
    @ViewBuilder let label: (_ hovered: Bool) -> Label

    var body: some View {
        Button(action: action) { Face(label: label) }.buttonStyle(.press)
    }

    private struct Face: View {
        let label: (Bool) -> Label
        @Environment(\.hovered) private var hovered

        var body: some View {
            label(hovered).contentShape(Rectangle())
        }
    }
}

/// A thread's star: lit in the star colour when starred, and on hover, over a wash of it.
struct StarButton: View {
    let starred: Bool
    var size: CGFloat = 20
    let action: () -> Void

    var body: some View {
        PlainButton(help: starred ? "Unstar" : "Star", tint: Tokens.star, action: action) {
            Face(starred: starred, size: size)
        }
    }

    private struct Face: View {
        let starred: Bool
        let size: CGFloat
        @Environment(\.hovered) private var hovered

        var body: some View {
            Image(starred ? .starFilled : .star, size: size)
                .foregroundStyle(starred || hovered ? Tokens.star.color : Tokens.mutedStrongerForeground.color)
        }
    }
}

extension View {
    /// A menu's icons and checks in the text's colour, as the system's menus draw them, not the app's tint.
    func menuTint() -> some View {
        tint(Tokens.foreground.color)
    }
}
