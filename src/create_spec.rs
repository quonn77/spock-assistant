//! "Create Spock specification" for a Java or Groovy class. Pure, unit-tested natively.
//!
//! `<module>/src/main/{java,groovy}/<pkg>/Foo.java` -> `<module>/src/test/groovy/<pkg>/FooSpec.groovy`.

/// What kind of type the file declares, which decides how the subject is created.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
enum Shape {
    /// A class whose instances can be created with `new Foo()`.
    Plain,
    /// A class with constructors, none without parameters.
    NeedsArguments,
    Interface,
    Abstract,
    /// Enum, record, annotation: no subject field.
    Other,
}

/// The spec to create: its path (same separators as the source) and text.
#[derive(Debug, PartialEq, Eq)]
pub struct NewSpec {
    pub path: String,
    pub class: String,
    pub text: String,
}

fn package_of(text: &str) -> Option<String> {
    text.lines().map(str::trim).find_map(|l| {
        let rest = l.strip_prefix("package")?;
        rest.starts_with(char::is_whitespace).then(|| rest.trim().trim_end_matches(';').trim().to_owned())
    })
}

fn shape(text: &str, class: &str) -> Shape {
    let words = |l: &str| l.split(|c: char| !(c.is_alphanumeric() || c == '_')).filter(|w| !w.is_empty()).map(str::to_owned).collect::<Vec<_>>();
    let mut declaration = None;
    for line in text.lines() {
        let t = line.trim_start();
        if t.starts_with("//") || t.starts_with('*') || t.starts_with("import") || t.starts_with("package") {
            continue;
        }
        let w = words(t);
        if let Some(i) = w.iter().position(|x| x == class)
            && i > 0
            && matches!(w[i - 1].as_str(), "class" | "interface" | "enum" | "record" | "trait")
        {
            declaration = Some((w[i - 1].clone(), w[..i - 1].contains(&"abstract".to_owned()), t.starts_with('@') && t.contains("@interface")));
            break;
        }
    }
    let Some((keyword, is_abstract, annotation)) = declaration else { return Shape::Plain };
    match keyword.as_str() {
        _ if annotation => Shape::Other,
        "interface" | "trait" => Shape::Interface,
        "enum" | "record" => Shape::Other,
        _ if is_abstract => Shape::Abstract,
        _ => {
            // Constructors: a line starting (after modifiers) with `Foo(`.
            let mut any = false;
            let mut no_args = false;
            for line in text.lines() {
                let mut t = line.trim_start();
                for m in ["public ", "protected ", "private "] {
                    t = t.strip_prefix(m).unwrap_or(t).trim_start();
                }
                if let Some(rest) = t.strip_prefix(class)
                    && let Some(args) = rest.trim_start().strip_prefix('(')
                {
                    any = true;
                    no_args |= args.trim_start().starts_with(')');
                }
            }
            if any && !no_args { Shape::NeedsArguments } else { Shape::Plain }
        }
    }
}

fn field_name(class: &str) -> String {
    let mut c = class.chars();
    c.next().map(|f| f.to_lowercase().chain(c).collect()).unwrap_or_default()
}

/// The spec for the Java or Groovy source at `path`, if it is a main source of a Maven/Gradle layout.
pub fn spec_for(path: &str, text: &str) -> Option<NewSpec> {
    let unix = path.replace('\\', "/");
    let (base, rest) = ["/src/main/java/", "/src/main/groovy/"].iter().find_map(|m| unix.split_once(m))?;
    let (dir, file) = rest.rsplit_once('/').unwrap_or(("", rest));
    let class = file.strip_suffix(".java").or_else(|| file.strip_suffix(".groovy"))?;
    if class.is_empty() || !class.chars().next()?.is_uppercase() || class.ends_with("Spec") {
        return None;
    }
    let package = package_of(text).unwrap_or_else(|| dir.replace('/', "."));
    let pkg_dir = if package.is_empty() { String::new() } else { format!("{}/", package.replace('.', "/")) };
    let spec = format!("{class}Spec");
    let mut out = format!("{base}/src/test/groovy/{pkg_dir}{spec}.groovy");
    if path.contains('\\') && !path.contains('/') {
        out = out.replace('/', "\\");
    }

    let field = field_name(class);
    let shape = shape(text, class);
    let mut imports = vec!["spock.lang.Specification"];
    if shape != Shape::Other {
        imports.push("spock.lang.Subject");
    }
    let mut body = String::new();
    match shape {
        Shape::Plain => body.push_str(&format!("    @Subject\n    {class} {field} = new {class}()\n\n")),
        Shape::NeedsArguments => body.push_str(&format!("    @Subject\n    {class} {field}\n\n    def setup() {{\n        // {class} has no constructor without arguments: create it here.\n    }}\n\n")),
        Shape::Interface => body.push_str(&format!("    @Subject\n    {class} {field} = Mock()\n\n")),
        Shape::Abstract => body.push_str(&format!("    @Subject\n    {class} {field} = Spy()\n\n")),
        Shape::Other => {}
    }
    body.push_str("    def \"does something\"() {\n        given:\n\n        when:\n\n        then:\n        true\n    }\n");

    let mut text = String::new();
    if !package.is_empty() {
        text.push_str(&format!("package {package}\n\n"));
    }
    for i in imports {
        text.push_str(&format!("import {i}\n"));
    }
    text.push_str(&format!("\nclass {spec} extends Specification {{\n\n{body}}}\n"));
    Some(NewSpec { path: out, class: spec, text })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_java_class_gets_a_groovy_spec_in_the_test_tree_of_its_module() {
        let src = "package org.acme.core;\n\nimport java.util.List;\n\npublic class PriceCalculator {\n    public int total(List<Integer> p) { return 0; }\n}\n";
        let s = spec_for("/p/core/src/main/java/org/acme/core/PriceCalculator.java", src).unwrap();
        assert_eq!(s.path, "/p/core/src/test/groovy/org/acme/core/PriceCalculatorSpec.groovy");
        assert_eq!(s.class, "PriceCalculatorSpec");
        assert_eq!(
            s.text,
            "package org.acme.core\n\nimport spock.lang.Specification\nimport spock.lang.Subject\n\nclass PriceCalculatorSpec extends Specification {\n\n    @Subject\n    PriceCalculator priceCalculator = new PriceCalculator()\n\n    def \"does something\"() {\n        given:\n\n        when:\n\n        then:\n        true\n    }\n}\n"
        );
    }

    #[test]
    fn the_subject_follows_the_kind_of_type() {
        let make = |src: &str| spec_for("/p/src/main/java/a/Foo.java", src).unwrap().text;
        assert!(make("package a;\npublic interface Foo {}\n").contains("Foo foo = Mock()"));
        assert!(make("package a;\npublic abstract class Foo {}\n").contains("Foo foo = Spy()"));
        let args = make("package a;\npublic class Foo {\n    private final Bar bar;\n    public Foo(Bar bar) { this.bar = bar; }\n}\n");
        assert!(args.contains("    Foo foo\n") && args.contains("no constructor without arguments"), "{args}");
        assert!(make("package a;\npublic class Foo {\n    Foo() {}\n    Foo(int x) {}\n}\n").contains("= new Foo()"));
        let e = make("package a;\npublic enum Foo { A }\n");
        assert!(!e.contains("@Subject") && !e.contains("spock.lang.Subject"));
    }

    #[test]
    fn groovy_sources_windows_paths_and_files_that_are_not_main_sources() {
        let s = spec_for(r"D:\p\m\src\main\groovy\x\Util.groovy", "class Util {}\n").unwrap();
        assert_eq!(s.path, r"D:\p\m\src\test\groovy\x\UtilSpec.groovy");
        assert!(s.text.starts_with("package x\n"), "package from the folders when the source has none");
        assert_eq!(spec_for("/p/src/test/groovy/a/FooSpec.groovy", "class FooSpec {}"), None);
        assert_eq!(spec_for("/p/src/main/java/a/package-info.java", "package a;"), None);
        assert_eq!(spec_for("/p/src/main/resources/a/Foo.java", ""), None);
        assert!(spec_for("/p/src/main/java/Foo.java", "class Foo {}").unwrap().text.starts_with("import spock"));
    }
}
