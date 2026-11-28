import SwiftUI

/// People's names in a line that wraps as text does, each a button that opens the person, with
/// what follows each (",", " to") muted. `addresses` writes each address after its name, as a
/// message's details do.
struct NameLine: View {
    let names: [Named]
    var style: TextStyle = .label
    var color: Color = Tokens.mutedForeground.color
    var addresses = false
    let open: (String) -> Void

    var body: some View {
        FlowLayout(spacing: Space.xxs, lineSpacing: Space.xxs, stretchesLast: false) {
            ForEach(Array(names.enumerated()), id: \.offset) { _, named in
                HStack(spacing: 0) {
                    PlainButton(help: named.email, flush: true) { open(named.email) } label: {
                        Text(named.label).textStyle(style, color: color).lineLimit(1)
                    }
                    if addresses, named.email != named.label {
                        Text(" " + named.email).textStyle(style, color: Tokens.mutedStrongerForeground.color).lineLimit(1).textSelection(.enabled)
                    }
                    if !named.then.isEmpty {
                        Text(named.then).textStyle(style, color: Tokens.mutedStrongerForeground.color)
                    }
                }
            }
        }
    }
}
