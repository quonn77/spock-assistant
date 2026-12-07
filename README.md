# Spock Assistant

> Unofficial [Spock Framework](https://spockframework.org) support for
> [OpenIDEA](https://github.com/l0ng-ai/openidea). Not affiliated with, endorsed by, or
> maintained by the Spock Framework project. Licensed under the Apache License 2.0.

Brings the everyday Spock workflow of IntelliJ IDEA to OpenIDEA.

## Status: early, step 1 in progress

Plugin id `quonn77.spock-assistant`. Planned, in this order:

1. **Run tests and see results** — *first brick done, not yet verified inside OpenIDEA.*
   - Done (unit-tested, and the Maven filter checked on a real Spock project): a `Spock specs (mvn test)`
     run configuration for the whole project plus one per Maven module (own working directory, own reports); results in the test tree per spec and per
     feature (passed / failed / skipped, duration, failure message); rerun failed tests and run a
     single feature (`-Dtest=Class#feature`).
   - How: Surefire's console only names test classes, so the per-feature results are read from the
     `target/surefire-reports/TEST-<class>.xml` of each class when it is done. Needs `process:mvn` and `project.read`.
   - Gutter run icons on spec classes and feature methods (run the class or one feature in its module). Not yet: Gradle, the whole-project run in multi-module trees shows totals per class only (reports are per module).
   - Debug: from the test tree (right-click a spec or a feature, Debug) after a run; it reuses the
     same `-Dtest=` filter with OpenIDEA's Java debugger. Debugging the whole module run configuration
     from the run selector works too. No Debug icon in the gutter: a plugin can only debug an
     existing run configuration, so it could not filter by class or feature.
   - Breakpoints in specs: OpenIDEA places breakpoints only in files of languages with their own
     debugger, and Groovy has none (specs are debugged with the Java debugger). Turn on
     **Settings › Debugger › Breakpoints › Allow placing breakpoints in any file**: then a click in
     the gutter of a `.groovy` spec sets the breakpoint, and the Java debugger stops on it.
2. **Block validation** — *first part done, not yet verified inside OpenIDEA.*
   - Done: errors while typing on misplaced block labels in Groovy specs: `then` without a
     `when`, `when` without a `then`, `given`/`setup` not first, `cleanup` followed by anything but
     `where`, blocks after `where`. `and:` continues the block before it; labels inside closures,
     strings and comments are ignored.
   - Not yet: empty blocks, quick fixes, unknown labels.
3. **Completion** — *done, not yet verified inside OpenIDEA.* In Groovy specs: block labels at the
   start of a line in a feature method; `thrown`, `Mock`, `Stub`, `Spy`, `with`, `verifyAll`, `old`,
   ... inside feature methods; feature templates (given-when-then, expect, data-driven), fixture
   methods and Spock annotations (`@Shared`, `@Unroll`, `@IgnoreIf`, ...) in the class body. General
   Groovy completion comes from `groovy-language-server`, which OpenIDEA starts when it is on PATH.
   - **Use the fork [quonn77/groovy-language-server](https://github.com/quonn77/groovy-language-server)**
     until its changes are accepted upstream
     ([GroovyLanguageServer/groovy-language-server](https://github.com/GroovyLanguageServer/groovy-language-server)).
     OpenIDEA waits for the server before asking plugins for completions, so a slow server delays
     the Spock ones too. The upstream server recompiles every Groovy file of the workspace on each
     keystroke, which on a large multi-module project takes seconds; the fork compiles only the
     module of the edited file, waits 300 ms after the last keystroke, and resolves each Maven
     module's dependencies with `mvn dependency:build-classpath` (completion after an edit: 3.8 s
     before, 55 ms after, on such a project).
   - Download `groovy-language-server-all.jar` from the
     [v1.0.0-fork.1 release](https://github.com/quonn77/groovy-language-server/releases/tag/v1.0.0-fork.1)
     ([direct link](https://github.com/quonn77/groovy-language-server/releases/download/v1.0.0-fork.1/groovy-language-server-all.jar)),
     or build it with `gradlew build` (JDK 17 or newer) and use `build/libs/groovy-language-server-all.jar`.
     It needs Java 17 or newer to run.
   - On Windows OpenIDEA starts only programs with a `PATHEXT` extension, not a `.jar`: point the
     server's Path (Settings › Language Servers) to a launcher `groovy-language-server.cmd` placed
     next to the jar, containing `@java -jar "%~dp0groovy-language-server-all.jar" %*`.
4. **Create a specification** — *done, not yet verified inside OpenIDEA.* On a main Java or Groovy
   class (`src/main/java` or `src/main/groovy`), Alt+Enter offers "Create Spock specification
   FooSpec": it creates `src/test/groovy/<package>/FooSpec.groovy` in the same module, with the
   package, `extends Specification`, an `@Subject` field (`new Foo()`, `Mock()` for an interface,
   `Spy()` for an abstract class, left for `setup()` when every constructor needs arguments) and a
   sample feature, then opens it. Not offered when the spec already exists. No "New file" template:
   OpenIDEA fills `$PACKAGE$` only for Java and Kotlin templates.

## Build

Requires Rust (`wasm32-wasip2` target) and the `openidea-plugin` tool, see the
[OpenIDEA quickstart](https://github.com/l0ng-ai/openidea/blob/main/docs/en/plugins/quickstart.mdx).

```sh
cargo test
openidea-plugin build
openidea-plugin link     # then Settings > Plugins in OpenIDEA
```

## License

[Apache License 2.0](LICENSE). See [NOTICE](NOTICE) for attribution.

This plugin is a clean-room reimplementation for OpenIDEA's Rust/WASM plugin API, informed by
[Spock IntelliJ Plugin](https://github.com/lobodpav/spock-intellij-plugin) by Pavel Lobodinsky
(Apache-2.0, archived). Spock itself is Apache-2.0 too. Third-party names are used only to say
what this plugin works with; they belong to their owners.
