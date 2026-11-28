//! Spock completions: block labels, feature and fixture templates, Spock helpers and annotations.
//! Pure, unit-tested natively. Where the caret is comes from the same line scan as the block checks.

use crate::blocks::{depths, is_method_header, state_at_end};
use crate::spec::is_spec_class;

/// Where the caret is.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Place {
    /// Top level of a method body in a spec: blocks and helpers.
    Feature,
    /// Deeper inside a method body (a closure, an `if`): helpers only.
    Nested,
    /// Class body of a spec: feature and fixture templates, annotations.
    SpecBody,
    Other,
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Kind {
    Keyword,
    Snippet,
    Method,
    Annotation,
}

/// One proposal. `insert` uses snippet syntax when `snippet` is set (`\t` is one indent level).
#[derive(Debug, PartialEq, Eq)]
pub struct Item {
    pub label: &'static str,
    pub detail: &'static str,
    pub insert: &'static str,
    pub snippet: bool,
    pub kind: Kind,
}

const fn item(label: &'static str, detail: &'static str, insert: &'static str, snippet: bool, kind: Kind) -> Item {
    Item { label, detail, insert, snippet, kind }
}

const BLOCKS: [Item; 8] = [
    item("given:", "Spock block: preconditions", "given:\n", false, Kind::Keyword),
    item("setup:", "Spock block: alias of given", "setup:\n", false, Kind::Keyword),
    item("when:", "Spock block: the stimulus", "when:\n", false, Kind::Keyword),
    item("then:", "Spock block: expected outcome", "then:\n", false, Kind::Keyword),
    item("expect:", "Spock block: stimulus and outcome", "expect:\n", false, Kind::Keyword),
    item("and:", "Spock block: continues the previous one", "and:\n", false, Kind::Keyword),
    item("cleanup:", "Spock block: frees resources", "cleanup:\n", false, Kind::Keyword),
    item("where:", "Spock block: data for the feature", "where:\n", false, Kind::Keyword),
];

const HELPERS: [Item; 11] = [
    item("thrown", "Spock: expects an exception", "thrown(${1:Exception})", true, Kind::Method),
    item("notThrown", "Spock: expects no such exception", "notThrown(${1:Exception})", true, Kind::Method),
    item("noExceptionThrown", "Spock: expects no exception", "noExceptionThrown()", false, Kind::Method),
    item("Mock", "Spock: mock object", "Mock(${1:Type})", true, Kind::Method),
    item("Stub", "Spock: stub object", "Stub(${1:Type})", true, Kind::Method),
    item("Spy", "Spock: spy object", "Spy(${1:Type})", true, Kind::Method),
    item("GroovyMock", "Spock: Groovy mock object", "GroovyMock(${1:Type})", true, Kind::Method),
    item("with", "Spock: conditions on one object", "with(${1:target}) {\n\t$0\n}", true, Kind::Method),
    item("verifyAll", "Spock: soft assertions", "verifyAll(${1:target}) {\n\t$0\n}", true, Kind::Method),
    item("old", "Spock: value before the when block", "old(${1:expression})", true, Kind::Method),
    item("interaction", "Spock: groups interactions", "interaction {\n\t$0\n}", true, Kind::Method),
];

const TEMPLATES: [Item; 7] = [
    item(
        "feature given-when-then",
        "Spock feature method",
        "def \"${1:does something}\"() {\n\tgiven:\n\t$2\n\n\twhen:\n\t$3\n\n\tthen:\n\t$0\n}",
        true,
        Kind::Snippet,
    ),
    item("feature expect", "Spock feature method", "def \"${1:does something}\"() {\n\texpect:\n\t$0\n}", true, Kind::Snippet),
    item(
        "feature data-driven",
        "Spock feature method with a where table",
        "def \"${1:does something} #${2:a}\"() {\n\texpect:\n\t$0\n\n\twhere:\n\t${2:a} | ${3:b}\n\t1 | 2\n}",
        true,
        Kind::Snippet,
    ),
    item("setup", "Spock fixture: before every feature", "def setup() {\n\t$0\n}", true, Kind::Snippet),
    item("cleanup", "Spock fixture: after every feature", "def cleanup() {\n\t$0\n}", true, Kind::Snippet),
    item("setupSpec", "Spock fixture: before the first feature", "def setupSpec() {\n\t$0\n}", true, Kind::Snippet),
    item("cleanupSpec", "Spock fixture: after the last feature", "def cleanupSpec() {\n\t$0\n}", true, Kind::Snippet),
];

const ANNOTATIONS: [Item; 11] = [
    item("@Shared", "Spock: field shared by all features", "@Shared", false, Kind::Annotation),
    item("@Subject", "Spock: object under specification", "@Subject", false, Kind::Annotation),
    item("@Unroll", "Spock: one result per iteration", "@Unroll", false, Kind::Annotation),
    item("@Ignore", "Spock: skip", "@Ignore", false, Kind::Annotation),
    item("@IgnoreIf", "Spock: skip when", "@IgnoreIf({ ${1:condition} })", true, Kind::Annotation),
    item("@Requires", "Spock: run only when", "@Requires({ ${1:condition} })", true, Kind::Annotation),
    item("@PendingFeature", "Spock: known to fail", "@PendingFeature", false, Kind::Annotation),
    item("@Timeout", "Spock: fail after seconds", "@Timeout(${1:10})", true, Kind::Annotation),
    item("@Issue", "Spock: linked issue", "@Issue(\"${1:id}\")", true, Kind::Annotation),
    item("@Title", "Spock: specification title", "@Title(\"${1:title}\")", true, Kind::Annotation),
    item("@Stepwise", "Spock: features in order, stop at the first failure", "@Stepwise", false, Kind::Annotation),
];

/// Byte offset of a UTF-16 column in a line (clamped to its end).
fn byte_at(line: &str, col: u32) -> usize {
    let mut units = 0;
    for (i, c) in line.char_indices() {
        if units >= col {
            return i;
        }
        units += c.len_utf16() as u32;
    }
    line.len()
}

/// The word being typed before the caret (letters, digits, `_`, a leading `@`), and its UTF-16 start column.
pub fn word_before(text: &str, line: u32, col: u32) -> (String, u32) {
    let l = text.lines().nth(line as usize).unwrap_or("");
    let before = &l[..byte_at(l, col)];
    let start = before
        .char_indices()
        .rev()
        .take_while(|(_, c)| c.is_alphanumeric() || *c == '_' || *c == '@')
        .last()
        .map_or(before.len(), |(i, _)| i);
    let word = &before[start..];
    (word.to_owned(), before[..start].encode_utf16().count() as u32)
}

/// Classifies the caret position.
pub fn place(text: &str, line: u32, col: u32) -> Place {
    let lines: Vec<&str> = text.lines().collect();
    let n = line as usize;
    let current = lines.get(n).copied().unwrap_or("");
    // Depth and code state at the caret: scan the text up to it.
    let mut prefix: String = lines[..n.min(lines.len())].iter().flat_map(|l| [*l, "\n"]).collect();
    prefix.push_str(&current[..byte_at(current, col)]);
    let (caret, in_code) = state_at_end(&prefix);
    if !in_code {
        return Place::Other;
    }
    let depth = depths(text);
    // Open spec class and method: (depth of the declaration, whether its body was entered).
    let mut spec: Option<(u32, bool)> = None;
    let mut method: Option<(u32, bool)> = None;
    for (i, l) in lines.iter().enumerate().take(n + 1) {
        let d = depth[i].0;
        for open in [&mut method, &mut spec] {
            match open {
                Some((at, entered)) if d > *at => *entered = true,
                Some((at, true)) if d <= *at => *open = None,
                _ => {}
            }
        }
        if spec.is_none() {
            method = None;
        }
        if i == n {
            break;
        }
        if is_spec_class(l) {
            spec = Some((d, false));
            method = None;
        } else if spec.is_some() && method.is_none() && is_method_header(l) {
            method = Some((d, false));
        }
    }
    let (spec, method) = (spec.map(|s| s.0), method.map(|m| m.0));
    match (spec, method) {
        (Some(_), Some(m)) if caret == m + 1 => Place::Feature,
        (Some(_), Some(m)) if caret > m + 1 => Place::Nested,
        (Some(s), _) if caret == s + 1 => Place::SpecBody,
        _ => Place::Other,
    }
}

/// Proposals for the caret position; the editor filters them by the typed word.
pub fn items(text: &str, line: u32, col: u32) -> Vec<&'static Item> {
    let (word, start) = word_before(text, line, col);
    let l = text.lines().nth(line as usize).unwrap_or("");
    // After `x.` (or `x?.`, `x*.`) the server completes members: nothing from Spock there.
    if l[..byte_at(l, start)].trim_end().ends_with('.') {
        return vec![];
    }
    let only_word_on_line = l[..byte_at(l, col)].trim_start() == word;
    let annotation = word.starts_with('@');
    match place(text, line, col) {
        Place::Feature if only_word_on_line && !annotation => BLOCKS.iter().chain(HELPERS.iter()).collect(),
        Place::Feature | Place::Nested if !annotation => HELPERS.iter().collect(),
        Place::SpecBody if annotation => ANNOTATIONS.iter().collect(),
        Place::SpecBody if only_word_on_line => TEMPLATES.iter().collect(),
        _ => vec![],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SPEC: &str = "package a\n\nclass FooSpec extends Specification {\n    \n    def \"f\"() {\n        \n        with(x) {\n            \n        }\n        def s = \"\n    }\n}\n\nclass Plain {\n    \n}\n";

    #[test]
    fn classifies_where_the_caret_is() {
        assert_eq!(place(SPEC, 3, 4), Place::SpecBody);
        assert_eq!(place(SPEC, 5, 8), Place::Feature);
        assert_eq!(place(SPEC, 7, 12), Place::Nested);
        assert_eq!(place(SPEC, 9, 17), Place::Other, "inside a string");
        assert_eq!(place(SPEC, 15, 4), Place::Other, "a class that is not a spec");
        assert_eq!(place(SPEC, 0, 0), Place::Other);
    }

    #[test]
    fn offers_blocks_only_at_the_start_of_a_line_in_a_feature() {
        let labels = |t: &str, l, c| items(t, l, c).iter().map(|i| i.label).collect::<Vec<_>>();
        let at_start = labels(SPEC, 5, 8);
        assert!(at_start.contains(&"when:") && at_start.contains(&"thrown"));
        let t = SPEC.replace("def \"f\"() {\n        \n", "def \"f\"() {\n        def e = th\n");
        let mid = labels(&t, 5, 18);
        assert!(!mid.contains(&"when:") && mid.contains(&"thrown"));
        assert!(labels(SPEC, 7, 12).contains(&"Mock"));
        let t = SPEC.replace("def \"f\"() {\n        \n", "def \"f\"() {\n        s.wi\n");
        assert_eq!(labels(&t, 5, 12), Vec::<&str>::new(), "members after a dot belong to the server");
        assert!(!labels(SPEC, 7, 12).contains(&"then:"));
    }

    #[test]
    fn spec_body_offers_templates_and_annotations() {
        let t = SPEC.replace("{\n    \n    def", "{\n    @Sh\n    def");
        let a: Vec<_> = items(&t, 3, 7).iter().map(|i| i.label).collect();
        assert!(a.contains(&"@Shared") && !a.contains(&"setup"));
        assert_eq!(word_before(&t, 3, 7), ("@Sh".into(), 4));
        let b: Vec<_> = items(SPEC, 3, 4).iter().map(|i| i.label).collect();
        assert!(b.contains(&"feature given-when-then") && b.contains(&"setupSpec"));
    }

    #[test]
    fn after_a_feature_the_class_body_is_back() {
        let t = "class FooSpec extends Specification {\n    def \"f\"() {\n        expect: true\n    }\n    \n}\n";
        assert_eq!(place(t, 4, 4), Place::SpecBody);
        assert_eq!(place(t, 2, 8), Place::Feature);
    }
}
