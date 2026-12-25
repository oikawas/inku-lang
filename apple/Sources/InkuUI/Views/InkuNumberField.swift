import SwiftUI

/// What a whole-number field accepts.
struct InkuNumberRule: Equatable {
    enum Problem: Equatable { case notANumber, outOfRange }

    var range: ClosedRange<Int>
    var step = 1
    /// An empty field stands for "not set" (`nil`).
    var allowsEmpty = false

    /// Web `parseGroupedNumber`, for whole numbers: digits, with or without commas between the thousands.
    func parse(_ text: String) -> Result<Int?, ParseError> {
        let typed = text.trimmingCharacters(in: .whitespacesAndNewlines)
        if typed.isEmpty { return allowsEmpty ? .success(nil) : .failure(ParseError(problem: .notANumber)) }
        guard typed.wholeMatch(of: #/-?(?:[0-9]+|[0-9]{1,3}(?:,[0-9]{3})+)/#) != nil else { return .failure(ParseError(problem: .notANumber)) }
        guard let number = Int(typed.replacingOccurrences(of: ",", with: "")), range.contains(number) else {
            return .failure(ParseError(problem: .outOfRange))
        }
        return .success(number)
    }

    /// The number one press of − or ＋ goes to from `number`; from an unset one, the least.
    func stepped(from number: Int?, by direction: Int) -> Int {
        guard let number else { return range.lowerBound }
        let (next, overflow) = number.addingReportingOverflow(step * direction)
        return overflow ? number : min(range.upperBound, max(range.lowerBound, next))
    }

    /// Web `formatGroupedNumber`.
    static func text(_ number: Int?) -> String {
        number.map { $0.formatted(.number.locale(Locale(identifier: "en_US")).grouping(.automatic)) } ?? ""
    }

    struct ParseError: Error, Equatable { let problem: Problem }
}

/// The state of one `InkuNumberField`: the typed text, the number it stands beside, and why the text was not taken.
@MainActor
@Observable
final class InkuNumberEntry {
    typealias Save = @MainActor (Int?) async throws -> Void
    enum Reason: Equatable { case problem(InkuNumberRule.Problem), failure(String) }

    var rule: InkuNumberRule
    /// The number last taken.
    private(set) var value: Int?
    private(set) var text: String
    private(set) var reason: Reason?
    /// Typed since the text was last tried.
    private var edited = false
    @ObservationIgnored private var saves = 0
    @ObservationIgnored private var last: Task<Void, Never>?
    private var saving = false

    init(value: Int?, rule: InkuNumberRule) {
        self.value = value
        self.rule = rule
        text = InkuNumberRule.text(value)
    }

    func type(_ typed: String) {
        guard typed != text else { return }
        text = typed
        edited = true
        reason = nil
    }

    /// The setting changed elsewhere. Typed text stays as it is.
    func show(_ number: Int?) {
        guard number != value, !saving else { return }
        let untouched = text == InkuNumberRule.text(value)
        value = number
        if untouched { text = InkuNumberRule.text(number) }
    }

    /// Return: takes the typed number, or keeps the text and says why not.
    func commit(_ save: @escaping Save) async {
        edited = false
        switch rule.parse(text) {
        case .failure(let error): reason = .problem(error.problem)
        case .success(let number): await take(number, save)
        }
    }

    /// The field was left: what was typed is taken as with Return, once (the Web input's `change`). A field that may
    /// be empty is one the Web keeps with a Save button, and leaving it takes nothing.
    func leave(_ save: @escaping Save) async {
        guard edited, !rule.allowsEmpty else { return }
        await commit(save)
    }

    /// − and ＋ start from the typed number, or from the taken one when the text is not a number.
    func step(by direction: Int, _ save: @escaping Save) async {
        await take(rule.stepped(from: base, by: direction), save)
    }

    func canStep(by direction: Int) -> Bool {
        guard let base else { return true }
        return direction < 0 ? base > rule.range.lowerBound : base < rule.range.upperBound
    }

    private var base: Int? {
        let typed = Int(text.trimmingCharacters(in: .whitespacesAndNewlines).replacingOccurrences(of: ",", with: ""))
        return typed ?? value
    }

    /// Saves follow one another, and one that a later press has overtaken is left out.
    private func take(_ number: Int?, _ save: @escaping Save) async {
        text = InkuNumberRule.text(number)
        edited = false
        reason = nil
        guard number != value || saving else { return }
        saves += 1
        let mine = saves, previous = last
        saving = true
        let task = Task { @MainActor in
            await previous?.value
            guard mine == saves else { return }
            do {
                try await save(number)
                value = number
            } catch {
                if mine == saves { reason = .failure(error.localizedDescription) }
            }
            if mine == saves { saving = false }
        }
        last = task
        await task.value
    }
}

/// A whole number with − before it and + after it (Web `NumberStepper.svelte`, `DemoPanel.svelte`). The typed text
/// stays until Return or leaving the field takes it; a number out of the range, or one that could not be saved, keeps the text and says
/// why under the field. `label` names the field, and the two buttons are named from it.
@MainActor
struct InkuNumberField: View {
    let display: DisplaySettings
    let label: String
    let value: Int?
    let rule: InkuNumberRule
    /// What an empty field shows, such as "無期限".
    var placeholder = ""
    /// The reason for a text that is not taken, in place of the shared sentence.
    var invalid: String?
    var width: CGFloat = 72
    let save: InkuNumberEntry.Save
    @State private var entry: InkuNumberEntry
    @FocusState private var focused: Bool

    init(display: DisplaySettings, label: String, value: Int?, rule: InkuNumberRule, placeholder: String = "",
         invalid: String? = nil, width: CGFloat = 72, save: @escaping InkuNumberEntry.Save) {
        assert(!label.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty, "a number field needs a name")
        self.display = display
        self.label = label
        self.value = value
        self.rule = rule
        self.placeholder = placeholder
        self.invalid = invalid
        self.width = width
        self.save = save
        _entry = State(initialValue: InkuNumberEntry(value: value, rule: rule))
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            HStack(spacing: 4) {
                stepButton("−", direction: -1)
                TextField(label, text: Binding(get: { entry.text }, set: { entry.type($0) }), prompt: Text(placeholder))
                    .labelsHidden()
                    .focused($focused)
                    .textFieldStyle(.roundedBorder).multilineTextAlignment(.center)
                    .inkuFont(12).monospacedDigit().inkuFixedWidth(width)
                    .accessibilityLabel(label)
                    .accessibilityHint(reason ?? "")
                    .onSubmit { Task { await entry.commit(save) } }
                    .onKeyPress(.upArrow) { step(1); return .handled }
                    .onKeyPress(.downArrow) { step(-1); return .handled }
                stepButton("+", direction: 1)
            }
            .inkuEndsEditingOnOutsidePress(isActive: focused) { focused = false }
            if let reason {
                Text(reason).inkuFont(12).foregroundStyle(.red).fixedSize(horizontal: false, vertical: true)
            }
        }
        .onChange(of: focused) { _, focused in if !focused { Task { await entry.leave(save) } } }
        .onChange(of: value) { _, number in entry.show(number) }
        .onChange(of: rule) { _, rule in entry.rule = rule }
    }

    private var reason: String? {
        switch entry.reason {
        case nil: nil
        case .failure(let message): display.message(message)
        case .problem: invalid ?? Self.rangeSentence(rule, display: display)
        }
    }

    static func rangeSentence(_ rule: InkuNumberRule, display: DisplaySettings) -> String {
        let least = InkuNumberRule.text(rule.range.lowerBound), most = InkuNumberRule.text(rule.range.upperBound)
        return rule.allowsEmpty
            ? display.label("\(least)〜\(most) の整数を入れるか、空欄にしてください。", "Enter a whole number from \(least) to \(most), or leave the field blank.")
            : display.label("\(least)〜\(most) の整数を入れてください。", "Enter a whole number from \(least) to \(most).")
    }

    static func stepName(_ label: String, direction: Int, display: DisplaySettings) -> String {
        direction < 0 ? display.webCopyFormat("stepDown", "%@を減らす", label) : display.webCopyFormat("stepUp", "%@を増やす", label)
    }

    private func step(_ direction: Int) {
        guard entry.canStep(by: direction) else { return }
        Task { await entry.step(by: direction, save) }
    }

    private func stepButton(_ sign: String, direction: Int) -> some View {
        Button(sign) { step(direction) }
            .buttonStyle(InkuGhostButtonStyle())
            .accessibilityLabel(Self.stepName(label, direction: direction, display: display))
            .disabled(!entry.canStep(by: direction))
    }
}
