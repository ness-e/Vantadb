//! tree-sitter symbol chunker (MGR-22 v1, FIND-299).
//!
//! Parses Rust, Python, TypeScript/TSX and Go with the real grammars and emits one
//! [`SymbolChunk`] per definition with exact spans (`start_position` /
//! `end_position`, never clamped to EOF). The line scanners in the crate root
//! stay as the fallback: they run when a grammar cannot be loaded or the file
//! does not parse (tree with `ERROR`), so a broken file never loses symbols.

use crate::{
    CallSite, ImportKind, ImportSpec, InheritanceKind, InheritanceSite, RouteFramework, RouteSite,
    SymbolChunk, TauriCommandSite, TauriInvokeSite,
};
use tree_sitter::{Language, Node, Parser};

/// Source family, which decides the node-kind mapping of a grammar.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Family {
    Rust,
    Python,
    Ts,
    Go,
}

/// Tree-sitter grammar for a detected language id, or `None` when the language
/// has no bundled grammar (the caller falls back to the line scanner).
fn grammar(lang: &str) -> Option<(Language, Family)> {
    let (language, family): (Language, Family) = match lang {
        "rust" => (tree_sitter_rust::LANGUAGE.into(), Family::Rust),
        "python" => (tree_sitter_python::LANGUAGE.into(), Family::Python),
        "typescript" => (
            tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into(),
            Family::Ts,
        ),
        // The TSX grammar is the honest grammar for `.tsx`/`.jsx` and for
        // plain JS: it is the TypeScript grammar plus JSX, and JS has no type
        // annotations for the TS extensions to misparse.
        "tsx" | "jsx" | "javascript" => (tree_sitter_typescript::LANGUAGE_TSX.into(), Family::Ts),
        "go" => (tree_sitter_go::LANGUAGE.into(), Family::Go),
        _ => return None,
    };
    Some((language, family))
}

/// One tree-sitter parse of a source file: what the indexer consumes.
pub(crate) struct TsExtraction {
    /// Symbol definitions (the chunker output).
    pub symbols: Vec<SymbolChunk>,
    /// Module references of the file's import declarations.
    pub imports: Vec<ImportSpec>,
    /// Call sites found in the tree (per grammar family): the raw material of the
    /// `calls` edges. A site is recorded only from a real call node, so a name
    /// in a comment or a string is never one.
    pub calls: Vec<CallSite>,
    /// Route registrations (Axum/Express/Django) with a literal URL: the raw
    /// material of the `route` symbols and their `handles` edges.
    pub routes: Vec<RouteSite>,
    /// Rust functions annotated `#[tauri::command]`: the Rust half of the
    /// Tauri IPC bridge.
    pub tauri_commands: Vec<TauriCommandSite>,
    /// Literal `invoke('name')` calls of TS/JS: the frontend half of the
    /// Tauri IPC bridge.
    pub tauri_invokes: Vec<TauriInvokeSite>,
    /// Inheritance declarations (`impl Trait for T`, `class X extends Y`, …):
    /// the raw material of the `implements`/`extends` edges (FIND-1098).
    pub inheritance: Vec<InheritanceSite>,
}

/// Parse `source` once and extract symbols, imports and call sites.
///
/// Returns `None` when the language has no bundled grammar, the grammar cannot
/// be loaded, or the source does not parse (the tree carries an `ERROR` node):
/// the caller then runs the legacy line scanner for symbols and indexes no
/// imports or calls (an unparseable file has no reliable module or call
/// references).
pub(crate) fn extract_ts(source: &str, lang: &str) -> Option<TsExtraction> {
    let (language, family) = grammar(lang)?;
    let mut parser = Parser::new();
    if parser.set_language(&language).is_err() {
        return None;
    }
    let tree = parser.parse(source, None)?;
    if tree.root_node().has_error() {
        return None;
    }
    let mut symbols = Vec::new();
    walk(tree.root_node(), source, family, &[], &[], &mut symbols);
    let mut imports = Vec::new();
    collect_imports(tree.root_node(), source, family, &mut imports);
    let mut calls = Vec::new();
    collect_calls(tree.root_node(), source, family, &mut calls);
    let mut routes = Vec::new();
    collect_routes(tree.root_node(), source, family, &mut routes);
    let mut tauri_commands = Vec::new();
    let mut tauri_invokes = Vec::new();
    collect_tauri(
        tree.root_node(),
        source,
        family,
        &mut tauri_commands,
        &mut tauri_invokes,
    );
    let mut inheritance = Vec::new();
    collect_inheritance(tree.root_node(), source, family, &mut inheritance);
    // The recursive walk meets a chained builder outer-first: sort by position
    // so routes are always in source order (stable keys, stable duplicate
    // suffixes, stable handler pairing downstream).
    routes.sort_by(|a, b| {
        (a.line_start, a.line_end, &a.url).cmp(&(b.line_start, b.line_end, &b.url))
    });
    Some(TsExtraction {
        symbols,
        imports,
        calls,
        routes,
        tauri_commands,
        tauri_invokes,
        inheritance,
    })
}

/// Extract symbols with tree-sitter (thin wrapper over [`extract_ts`]).
#[cfg(test)]
pub(crate) fn extract_symbols_ts(source: &str, lang: &str) -> Option<Vec<SymbolChunk>> {
    extract_ts(source, lang).map(|extraction| extraction.symbols)
}

/// Depth-first walk of one node's named children, carrying the doc comments
/// that immediately precede the next definition.
fn walk<'t>(
    node: Node<'t>,
    source: &str,
    family: Family,
    containers: &[String],
    initial: &[Node<'t>],
    out: &mut Vec<SymbolChunk>,
) {
    let mut pending: Vec<Node<'t>> = initial.to_vec();
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        if is_comment(child) {
            pending.push(child);
            continue;
        }
        // Attributes and decorators sit between a doc comment and the item it
        // documents: they are transparent, not a boundary.
        if (family == Family::Rust && child.kind() == "attribute_item")
            || (family == Family::Python && child.kind() == "decorator")
        {
            continue;
        }
        if matches!(child.kind(), "decorated_definition" | "export_statement") {
            // Transparent wrappers: forward the pending doc to the definition.
            walk(child, source, family, containers, &pending, out);
        } else {
            visit(child, source, family, containers, &pending, out);
        }
        pending.clear();
    }
}

/// Map one node to symbols (or descend into it).
fn visit<'t>(
    node: Node<'t>,
    source: &str,
    family: Family,
    containers: &[String],
    doc: &[Node<'t>],
    out: &mut Vec<SymbolChunk>,
) {
    match family {
        Family::Rust => visit_rust(node, source, containers, doc, out),
        Family::Python => visit_python(node, source, containers, doc, out),
        Family::Ts => visit_ts(node, source, containers, doc, out),
        Family::Go => visit_go(node, source, containers, doc, out),
    }
}

/// Rust: items are symbols; `impl`/`trait` are containers whose functions are
/// emitted as `Type::method` (the container itself is not a symbol).
fn visit_rust<'t>(
    node: Node<'t>,
    source: &str,
    containers: &[String],
    doc: &[Node<'t>],
    out: &mut Vec<SymbolChunk>,
) {
    match node.kind() {
        "impl_item" => {
            let name = node
                .child_by_field_name("type")
                .and_then(|ty| type_name(ty, source));
            let body = node.child_by_field_name("body").unwrap_or(node);
            match name {
                Some(name) => {
                    let mut nested: Vec<String> = containers.to_vec();
                    nested.push(name);
                    walk(body, source, Family::Rust, &nested, &[], out);
                }
                None => walk(body, source, Family::Rust, containers, &[], out),
            }
        }
        "trait_item" => {
            // FIND-1098: the trait itself is a symbol now — an `implements`
            // edge needs a node to point at (interfaces already were, in TS).
            emit_named(node, source, "trait", doc, out);
            if let Some(name) = field_name(node, "name", source) {
                let mut nested: Vec<String> = containers.to_vec();
                nested.push(name);
                let body = node.child_by_field_name("body").unwrap_or(node);
                walk(body, source, Family::Rust, &nested, &[], out);
            }
        }
        "function_item" | "function_signature_item" => {
            if let Some(name) = field_name(node, "name", source) {
                match containers.last() {
                    Some(container) => emit(
                        node,
                        source,
                        "method",
                        format!("{container}::{name}"),
                        doc,
                        out,
                    ),
                    None => emit(node, source, "fn", name, doc, out),
                }
            }
        }
        "mod_item" => {
            if let Some(name) = field_name(node, "name", source) {
                emit(node, source, "mod", name, doc, out);
            }
            if let Some(body) = node.child_by_field_name("body") {
                // v1 walks the whole tree: items of an inline module are indexed.
                walk(body, source, Family::Rust, containers, &[], out);
            }
        }
        "struct_item" => emit_named(node, source, "struct", doc, out),
        "enum_item" => emit_named(node, source, "enum", doc, out),
        "union_item" => emit_named(node, source, "union", doc, out),
        "const_item" => emit_named(node, source, "const", doc, out),
        "static_item" => emit_named(node, source, "static", doc, out),
        "type_item" => emit_named(node, source, "type", doc, out),
        _ => walk(node, source, Family::Rust, containers, &[], out),
    }
}

/// Python: classes are symbols and containers; functions are `def` at module
/// level and `Class::method` inside a class body.
fn visit_python<'t>(
    node: Node<'t>,
    source: &str,
    containers: &[String],
    doc: &[Node<'t>],
    out: &mut Vec<SymbolChunk>,
) {
    match node.kind() {
        "class_definition" => {
            if let Some(name) = field_name(node, "name", source) {
                emit(node, source, "class", name.clone(), doc, out);
                let mut nested: Vec<String> = containers.to_vec();
                nested.push(name);
                if let Some(body) = node.child_by_field_name("body") {
                    walk(body, source, Family::Python, &nested, &[], out);
                }
            }
        }
        "function_definition" => {
            if let Some(name) = field_name(node, "name", source) {
                match containers.last() {
                    Some(container) => emit(
                        node,
                        source,
                        "method",
                        format!("{container}::{name}"),
                        doc,
                        out,
                    ),
                    None => emit(node, source, "def", name, doc, out),
                }
            }
            // No descend: a nested def lives in the enclosing function's scope.
        }
        _ => walk(node, source, Family::Python, containers, &[], out),
    }
}

/// TypeScript/JS: classes are symbols and containers (methods become
/// `Class::method`); interfaces, type aliases, functions and arrow-function
/// variables keep the scanner's vocabulary.
fn visit_ts<'t>(
    node: Node<'t>,
    source: &str,
    containers: &[String],
    doc: &[Node<'t>],
    out: &mut Vec<SymbolChunk>,
) {
    match node.kind() {
        "class_declaration" | "abstract_class_declaration" => {
            let body = node.child_by_field_name("body");
            match field_name(node, "name", source) {
                Some(name) => {
                    emit(node, source, "class", name.clone(), doc, out);
                    let mut nested: Vec<String> = containers.to_vec();
                    nested.push(name);
                    if let Some(body) = body {
                        walk(body, source, Family::Ts, &nested, &[], out);
                    }
                }
                None => {
                    if let Some(body) = body {
                        walk(body, source, Family::Ts, containers, &[], out);
                    }
                }
            }
        }
        "interface_declaration" => emit_named(node, source, "interface", doc, out),
        "type_alias_declaration" => emit_named(node, source, "type", doc, out),
        "function_declaration" | "generator_function_declaration" => {
            emit_named(node, source, "function", doc, out)
        }
        "method_definition" => {
            if let (Some(container), Some(name)) =
                (containers.last(), field_name(node, "name", source))
            {
                // `constructor` is not a searchable symbol (scanner parity).
                if name != "constructor" {
                    emit(
                        node,
                        source,
                        "method",
                        format!("{container}::{name}"),
                        doc,
                        out,
                    );
                }
            }
        }
        "variable_declarator" => {
            let is_function = node.child_by_field_name("value").is_some_and(|value| {
                matches!(
                    value.kind(),
                    "arrow_function" | "function_expression" | "function"
                )
            });
            if is_function {
                if let Some(name) = field_name(node, "name", source) {
                    emit(node, source, "function", name, doc, out);
                }
            }
        }
        _ => walk(node, source, Family::Ts, containers, &[], out),
    }
}

/// Go: top-level `func` declarations are functions; methods are
/// `Receiver::name` (the receiver type is the container); type specs keep the
/// declaration kind (`struct`/`interface`), aliases stay `type`.
fn visit_go<'t>(
    node: Node<'t>,
    source: &str,
    containers: &[String],
    doc: &[Node<'t>],
    out: &mut Vec<SymbolChunk>,
) {
    match node.kind() {
        "function_declaration" => emit_named(node, source, "fn", doc, out),
        "method_declaration" => {
            if let Some(name) = field_name(node, "name", source) {
                let receiver = node
                    .child_by_field_name("receiver")
                    .and_then(|list| go_receiver_type(list, source));
                match receiver {
                    Some(receiver) => emit(
                        node,
                        source,
                        "method",
                        format!("{receiver}::{name}"),
                        doc,
                        out,
                    ),
                    None => emit(node, source, "method", name, doc, out),
                }
            }
        }
        "type_spec" => {
            if let Some(name) = field_name(node, "name", source) {
                let kind = match node.child_by_field_name("type").map(|ty| ty.kind()) {
                    Some("struct_type") => "struct",
                    Some("interface_type") => "interface",
                    _ => "type",
                };
                emit(node, source, kind, name, doc, out);
            }
        }
        "type_alias" => emit_named(node, source, "type", doc, out),
        _ => walk(node, source, Family::Go, containers, &[], out),
    }
}

/// Bare receiver type of a Go method: `(s *Server[T])` → `Server`.
fn go_receiver_type(list: Node<'_>, source: &str) -> Option<String> {
    let mut cursor = list.walk();
    let parameter = list
        .named_children(&mut cursor)
        .find(|child| child.kind() == "parameter_declaration")?;
    go_type_name(parameter.child_by_field_name("type")?, source)
}

/// Bare name of a Go type expression: pointers, parentheses, generics and
/// package qualifiers are unwrapped to the last type identifier.
fn go_type_name(node: Node<'_>, source: &str) -> Option<String> {
    match node.kind() {
        "type_identifier" => Some(node_text(node, source).to_string()),
        "pointer_type" | "parenthesized_type" => node
            .named_child(0)
            .and_then(|inner| go_type_name(inner, source)),
        "generic_type" => node
            .child_by_field_name("type")
            .and_then(|inner| go_type_name(inner, source)),
        "qualified_type" => node
            .child_by_field_name("name")
            .and_then(|inner| go_type_name(inner, source)),
        _ => None,
    }
}

// ── Import extraction ──────────────────────────────────────────────────────

/// Collect module references from every import construct of the tree.
///
/// Import declarations are not definitions, so they are not symbols on this
/// path: the indexer turns them into file→file `imports` edges instead.
fn collect_imports(node: Node<'_>, source: &str, family: Family, out: &mut Vec<ImportSpec>) {
    match family {
        Family::Rust => collect_imports_rust(node, source, out),
        Family::Python => collect_imports_python(node, source, out),
        Family::Ts => collect_imports_ts(node, source, out),
        // Go imports are module paths (`fmt`, `github.com/x/y`), not file
        // paths, and `ImportKind` has no Go variant (it lives in `lib.rs`,
        // outside this task's zone): no module reference is invented.
        Family::Go => {}
    }
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        collect_imports(child, source, family, out);
    }
}

/// Rust: `use` paths (expanded item by item) and `mod name;` declarations.
fn collect_imports_rust(node: Node<'_>, source: &str, out: &mut Vec<ImportSpec>) {
    match node.kind() {
        "use_declaration" => {
            if let Some(argument) = node.child_by_field_name("argument") {
                rust_use_paths(argument, source, "", out);
            }
        }
        "mod_item" if node.child_by_field_name("body").is_none() => {
            // `mod foo { … }` is inline: it has no file of its own.
            if let Some(name) = field_name(node, "name", source) {
                out.push(ImportSpec {
                    module: name,
                    kind: ImportKind::RustMod,
                });
            }
        }
        _ => {}
    }
}

/// Expand a Rust `use` argument into one module path per imported item:
/// `use a::{b, c::d};` → `a::b`, `a::c::d`; `use a::b as x;` → `a::b`.
fn rust_use_paths(node: Node<'_>, source: &str, prefix: &str, out: &mut Vec<ImportSpec>) {
    match node.kind() {
        "use_as_clause" => {
            if let Some(path) = node.child_by_field_name("path") {
                rust_use_paths(path, source, prefix, out);
            }
        }
        "scoped_use_list" => {
            let base = node
                .child_by_field_name("path")
                .map(|path| node_text(path, source))
                .unwrap_or("");
            let base = join_module_path(prefix, base);
            if let Some(list) = node.child_by_field_name("list") {
                rust_use_paths(list, source, &base, out);
            }
        }
        "use_list" => {
            let mut cursor = node.walk();
            for child in node.named_children(&mut cursor) {
                rust_use_paths(child, source, prefix, out);
            }
        }
        "use_wildcard" => {
            // `use foo::*` depends on the module `foo` itself.
            if !prefix.is_empty() {
                out.push(ImportSpec {
                    module: prefix.to_string(),
                    kind: ImportKind::Rust,
                });
            }
        }
        _ => {
            let path = join_module_path(prefix, node_text(node, source).trim());
            if !path.is_empty() && path != "self" {
                out.push(ImportSpec {
                    module: path,
                    kind: ImportKind::Rust,
                });
            }
        }
    }
}

/// Join a Rust module path prefix and one item path.
fn join_module_path(prefix: &str, path: &str) -> String {
    let path = path.trim();
    if prefix.is_empty() {
        path.to_string()
    } else if path.is_empty() {
        prefix.to_string()
    } else {
        format!("{prefix}::{path}")
    }
}

/// Python: `import a.b` and `from a.b import c` (module + member candidates).
fn collect_imports_python(node: Node<'_>, source: &str, out: &mut Vec<ImportSpec>) {
    match node.kind() {
        "import_statement" => {
            let mut cursor = node.walk();
            for child in node.children_by_field_name("name", &mut cursor) {
                if let Some(module) = python_dotted_name(child, source) {
                    out.push(ImportSpec {
                        module,
                        kind: ImportKind::Python { level: 0 },
                    });
                }
            }
        }
        "import_from_statement" => {
            let Some(module_node) = node.child_by_field_name("module_name") else {
                return;
            };
            let (module, level) = python_module(module_node, source);
            if !module.is_empty() {
                out.push(ImportSpec {
                    module: module.clone(),
                    kind: ImportKind::Python { level },
                });
            }
            // `from a.b import c` may import the submodule `a.b.c` (`c.py`) or
            // a name inside `a.b`; both candidates are offered and resolution
            // keeps only the ones that are real files.
            let mut cursor = node.walk();
            for child in node.children_by_field_name("name", &mut cursor) {
                if let Some(member) = python_dotted_name(child, source) {
                    let joined = if module.is_empty() {
                        member
                    } else {
                        format!("{module}.{member}")
                    };
                    out.push(ImportSpec {
                        module: joined,
                        kind: ImportKind::Python { level },
                    });
                }
            }
        }
        _ => {}
    }
}

/// Module text of a Python name node (`dotted_name` or `aliased_import`).
fn python_dotted_name(node: Node<'_>, source: &str) -> Option<String> {
    match node.kind() {
        "dotted_name" => Some(node_text(node, source).trim().to_string()),
        "aliased_import" => node
            .child_by_field_name("name")
            .and_then(|name| python_dotted_name(name, source)),
        _ => None,
    }
}

/// `(module, leading-dots level)` of a Python module reference.
fn python_module(node: Node<'_>, source: &str) -> (String, usize) {
    match node.kind() {
        "relative_import" => {
            let text = node_text(node, source).trim();
            let level = text.chars().take_while(|c| *c == '.').count();
            (text.trim_start_matches('.').trim().to_string(), level)
        }
        _ => (node_text(node, source).trim().to_string(), 0),
    }
}

/// TS/JS: `import … from "x"`, `export … from "x"`, `require("x")` and
/// dynamic `import("x")`.
fn collect_imports_ts(node: Node<'_>, source: &str, out: &mut Vec<ImportSpec>) {
    match node.kind() {
        "import_statement" | "export_statement" | "import_require_clause" => {
            if let Some(source_node) = node.child_by_field_name("source") {
                if let Some(module) = js_module_specifier(source_node, source) {
                    out.push(ImportSpec {
                        module,
                        kind: ImportKind::Js,
                    });
                }
            }
        }
        "call_expression" => {
            let Some(function) = node.child_by_field_name("function") else {
                return;
            };
            let name = node_text(function, source).trim();
            if name != "require" && name != "import" {
                return;
            }
            let Some(args) = node.child_by_field_name("arguments") else {
                return;
            };
            let mut cursor = args.walk();
            let first = args.named_children(&mut cursor).next();
            if let Some(first) = first {
                if let Some(module) = js_module_specifier(first, source) {
                    out.push(ImportSpec {
                        module,
                        kind: ImportKind::Js,
                    });
                }
            }
        }
        _ => {}
    }
}

/// String value of a JS module specifier node, without the quotes.
fn js_module_specifier(node: Node<'_>, source: &str) -> Option<String> {
    if node.kind() != "string" {
        return None;
    }
    let text = node_text(node, source).trim();
    let module = text.trim_matches(['\'', '"', '`']).trim();
    if module.is_empty() {
        None
    } else {
        Some(module.to_string())
    }
}

// ── Call-site extraction ───────────────────────────────────────────────────

/// Collect call sites from the whole tree.
///
/// Only real call nodes are recorded: a name in a comment, a string or a macro
/// invocation is never a call site (the grammar keeps them as distinct node
/// kinds), which is exactly what the textual `references` heuristic cannot
/// tell apart.
fn collect_calls(node: Node<'_>, source: &str, family: Family, out: &mut Vec<CallSite>) {
    match family {
        Family::Rust => collect_calls_rust(node, source, out),
        Family::Python => collect_calls_python(node, source, out),
        Family::Ts => collect_calls_ts(node, source, out),
        Family::Go => collect_calls_go(node, source, out),
    }
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        collect_calls(child, source, family, out);
    }
}

/// Rust: `call_expression` (`foo()`, `self.foo()`, `Type::foo()`, `foo::<T>()`).
/// `macro_invocation` is a different node kind and is deliberately not read.
fn collect_calls_rust(node: Node<'_>, source: &str, out: &mut Vec<CallSite>) {
    if node.kind() != "call_expression" {
        return;
    }
    let Some(function) = node.child_by_field_name("function") else {
        return;
    };
    if let Some((callee, receiver)) = rust_callee(function, source) {
        push_call(out, callee, receiver, node.start_position().row + 1);
    }
}

/// Callee (last segment) and receiver text of a Rust function expression.
fn rust_callee(function: Node<'_>, source: &str) -> Option<(String, Option<String>)> {
    match function.kind() {
        "identifier" => Some((identifier_text(function, source)?, None)),
        "field_expression" => {
            let receiver = function.child_by_field_name("value")?;
            let field = function.child_by_field_name("field")?;
            Some((
                identifier_text(field, source)?,
                Some(node_text(receiver, source).trim().to_string()),
            ))
        }
        "scoped_identifier" => {
            let path = function.child_by_field_name("path")?;
            let name = function.child_by_field_name("name")?;
            Some((
                identifier_text(name, source)?,
                Some(node_text(path, source).trim().to_string()),
            ))
        }
        "generic_function" => rust_callee(function.child_by_field_name("function")?, source),
        "parenthesized_expression" => rust_callee(function.named_child(0)?, source),
        _ => None,
    }
}

/// Python: `call` nodes (`foo()`, `self.foo()`, `x.foo()`).
fn collect_calls_python(node: Node<'_>, source: &str, out: &mut Vec<CallSite>) {
    if node.kind() != "call" {
        return;
    }
    let Some(function) = node.child_by_field_name("function") else {
        return;
    };
    let callee = match function.kind() {
        "identifier" => identifier_text(function, source).map(|name| (name, None)),
        "attribute" => {
            let object = function.child_by_field_name("object");
            let attribute = function.child_by_field_name("attribute");
            match (object, attribute) {
                (Some(object), Some(attribute)) => identifier_text(attribute, source)
                    .map(|name| (name, Some(node_text(object, source).trim().to_string()))),
                _ => None,
            }
        }
        _ => None,
    };
    if let Some((callee, receiver)) = callee {
        push_call(out, callee, receiver, node.start_position().row + 1);
    }
}

/// TypeScript/JS: `call_expression` (`foo()`, `x.foo()`, `this.foo()`).
/// `new_expression` is not a name-resolved call and is not read.
fn collect_calls_ts(node: Node<'_>, source: &str, out: &mut Vec<CallSite>) {
    if node.kind() != "call_expression" {
        return;
    }
    let Some(function) = node.child_by_field_name("function") else {
        return;
    };
    let callee = match function.kind() {
        "identifier" => identifier_text(function, source).map(|name| (name, None)),
        "member_expression" => {
            let object = function.child_by_field_name("object");
            let property = function.child_by_field_name("property");
            match (object, property) {
                (Some(object), Some(property)) => identifier_text(property, source)
                    .map(|name| (name, Some(node_text(object, source).trim().to_string()))),
                _ => None,
            }
        }
        _ => None,
    };
    if let Some((callee, receiver)) = callee {
        push_call(out, callee, receiver, node.start_position().row + 1);
    }
}

/// Go: `call_expression` (`foo()`, `x.foo()`, `pkg.Foo()`).
fn collect_calls_go(node: Node<'_>, source: &str, out: &mut Vec<CallSite>) {
    if node.kind() != "call_expression" {
        return;
    }
    let Some(function) = node.child_by_field_name("function") else {
        return;
    };
    let callee = match function.kind() {
        "identifier" => identifier_text(function, source).map(|name| (name, None)),
        "selector_expression" => {
            let operand = function.child_by_field_name("operand");
            let field = function.child_by_field_name("field");
            match (operand, field) {
                (Some(operand), Some(field)) => identifier_text(field, source)
                    .map(|name| (name, Some(node_text(operand, source).trim().to_string()))),
                _ => None,
            }
        }
        _ => None,
    };
    if let Some((callee, receiver)) = callee {
        push_call(out, callee, receiver, node.start_position().row + 1);
    }
}

/// Record one call site.
fn push_call(out: &mut Vec<CallSite>, callee: String, receiver: Option<String>, line: usize) {
    if callee.is_empty() {
        return;
    }
    out.push(CallSite {
        callee,
        receiver,
        line,
    });
}

// ── Inheritance extraction (FIND-1098) ─────────────────────────────────────

/// Inheritance declarations of the tree, per family. Only real declaration
/// nodes are read: a name in a comment or a string is never a supertype.
/// Go has none (embedding is composition, not inheritance).
fn collect_inheritance(
    node: Node<'_>,
    source: &str,
    family: Family,
    out: &mut Vec<InheritanceSite>,
) {
    match family {
        Family::Rust => collect_inheritance_rust(node, source, out),
        Family::Python => collect_inheritance_python(node, source, out),
        Family::Ts => collect_inheritance_ts(node, source, out),
        Family::Go => {}
    }
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        collect_inheritance(child, source, family, out);
    }
}

/// Record one inheritance declaration; empty names never become sites.
fn push_inheritance(
    out: &mut Vec<InheritanceSite>,
    derived: String,
    base: String,
    kind: InheritanceKind,
    line: usize,
) {
    if derived.is_empty() || base.is_empty() {
        return;
    }
    out.push(InheritanceSite {
        derived,
        base,
        kind,
        line,
    });
}

/// Rust: `impl Trait for Type` (`implements`) and super-traits
/// (`trait Sub: Super`, `extends`). An inherent `impl Type` has no trait
/// child and records nothing.
fn collect_inheritance_rust(node: Node<'_>, source: &str, out: &mut Vec<InheritanceSite>) {
    match node.kind() {
        "impl_item" => {
            let (Some(trait_node), Some(type_node)) = (
                node.child_by_field_name("trait"),
                node.child_by_field_name("type"),
            ) else {
                return;
            };
            if let (Some(derived), Some(base)) =
                (type_name(type_node, source), type_name(trait_node, source))
            {
                push_inheritance(
                    out,
                    derived,
                    base,
                    InheritanceKind::Implements,
                    node.start_position().row + 1,
                );
            }
        }
        "trait_item" => {
            let Some(name) = field_name(node, "name", source) else {
                return;
            };
            // tree-sitter-rust: the supertrait list is the `bounds` field
            // (`trait_bounds`, named children are the bound types).
            let Some(bounds) = node.child_by_field_name("bounds") else {
                return;
            };
            let mut cursor = bounds.walk();
            for child in bounds.named_children(&mut cursor) {
                if let Some(base) = type_name(child, source) {
                    push_inheritance(
                        out,
                        name.clone(),
                        base,
                        InheritanceKind::Extends,
                        node.start_position().row + 1,
                    );
                }
            }
        }
        _ => {}
    }
}

/// Python: `class X(Base, Mixin)` — each superclass is an `extends` site.
fn collect_inheritance_python(node: Node<'_>, source: &str, out: &mut Vec<InheritanceSite>) {
    if node.kind() != "class_definition" {
        return;
    }
    let Some(name) = field_name(node, "name", source) else {
        return;
    };
    let Some(supers) = node.child_by_field_name("superclasses") else {
        return;
    };
    let mut cursor = supers.walk();
    for child in supers.named_children(&mut cursor) {
        if let Some(base) = python_base_name(child, source) {
            push_inheritance(
                out,
                name.clone(),
                base,
                InheritanceKind::Extends,
                node.start_position().row + 1,
            );
        }
    }
}

/// Base name of a Python superclass expression: the identifier, the last
/// segment of a dotted name, or the head of a subscript (`Generic[T]`).
fn python_base_name(node: Node<'_>, source: &str) -> Option<String> {
    match node.kind() {
        "identifier" => identifier_text(node, source),
        "dotted_name" => node_text(node, source)
            .rsplit('.')
            .next()
            .filter(|s| !s.is_empty())
            .map(str::to_string),
        "subscript" => node
            .child_by_field_name("value")
            .and_then(|value| python_base_name(value, source)),
        _ => None,
    }
}

/// TS/JS: `class X extends Y implements Z` and `interface A extends B`.
/// The heritage clauses live outside the class body, which is never scanned.
fn collect_inheritance_ts(node: Node<'_>, source: &str, out: &mut Vec<InheritanceSite>) {
    if !matches!(
        node.kind(),
        "class_declaration" | "abstract_class_declaration" | "interface_declaration"
    ) {
        return;
    }
    let Some(name) = field_name(node, "name", source) else {
        return;
    };
    let body = node.child_by_field_name("body");
    collect_ts_heritage(
        node,
        source,
        &name,
        node.start_position().row + 1,
        body,
        out,
    );
}

fn collect_ts_heritage(
    node: Node<'_>,
    source: &str,
    derived: &str,
    line: usize,
    body: Option<Node<'_>>,
    out: &mut Vec<InheritanceSite>,
) {
    if Some(node) == body {
        return;
    }
    match node.kind() {
        "extends_clause" => {
            let value = node
                .child_by_field_name("value")
                .or_else(|| node.named_child(0));
            if let Some(base) = value.and_then(|v| ts_type_name(v, source)) {
                push_inheritance(
                    out,
                    derived.to_string(),
                    base,
                    InheritanceKind::Extends,
                    line,
                );
            }
            return;
        }
        "implements_clause" => {
            let mut cursor = node.walk();
            for child in node.named_children(&mut cursor) {
                if let Some(base) = ts_type_name(child, source) {
                    push_inheritance(
                        out,
                        derived.to_string(),
                        base,
                        InheritanceKind::Implements,
                        line,
                    );
                }
            }
            return;
        }
        _ => {}
    }
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        collect_ts_heritage(child, source, derived, line, body, out);
    }
}

/// Bare name of a TS type reference: `Foo`, `Foo<T>` → `Foo`, `a.b.C` → `C`.
fn ts_type_name(node: Node<'_>, source: &str) -> Option<String> {
    match node.kind() {
        "type_identifier" | "identifier" => identifier_text(node, source),
        "generic_type" => node
            .child_by_field_name("name")
            .and_then(|name| ts_type_name(name, source)),
        "member_expression" => node
            .child_by_field_name("property")
            .and_then(|property| identifier_text(property, source)),
        _ => None,
    }
}

/// Text of a node when it is a single identifier token (no whitespace): a
/// callee is an identifier, never an arbitrary expression text.
fn identifier_text(node: Node<'_>, source: &str) -> Option<String> {
    let text = node_text(node, source).trim();
    if text.is_empty() || text.chars().any(char::is_whitespace) {
        return None;
    }
    Some(text.to_string())
}

// ── Route extraction ───────────────────────────────────────────────────────

/// Axum HTTP method helpers that wrap a handler: `get(h)`, `post(h)`, …
const AXUM_ROUTE_METHODS: [&str; 9] = [
    "get", "post", "put", "delete", "patch", "head", "options", "trace", "any",
];

/// Express objects recognized as an app/router. A member call on any other
/// object (`cache.get("k", default)`) is not a route registration.
const EXPRESS_APP_OBJECTS: [&str; 3] = ["app", "router", "server"];

/// Express methods that register a request handler.
const EXPRESS_ROUTE_METHODS: [&str; 8] = [
    "get", "post", "put", "delete", "patch", "all", "options", "head",
];

/// Collect route registrations from the whole tree.
///
/// Only the three frameworks the repo actually uses are recognized (Axum,
/// Express, Django) and only with a literal URL: a dynamic path (`format!`, a
/// variable, a template with substitutions) is not a route the index can name,
/// so it is never invented. A registration is recorded from its real AST node
/// (a `.route(…)` method call, an `app.get(…)` member call, a `path(…)` call),
/// never from text.
fn collect_routes(node: Node<'_>, source: &str, family: Family, out: &mut Vec<RouteSite>) {
    match family {
        Family::Rust => collect_routes_rust(node, source, out),
        Family::Python => collect_routes_python(node, source, out),
        Family::Ts => collect_routes_ts(node, source, out),
        // Go: no supported router grammar in this slice.
        Family::Go => {}
    }
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        collect_routes(child, source, family, out);
    }
}

/// Axum: `.route("/x", get(handler))` (a handler may also be passed directly).
fn collect_routes_rust(node: Node<'_>, source: &str, out: &mut Vec<RouteSite>) {
    if node.kind() != "call_expression" {
        return;
    }
    let Some(function) = node.child_by_field_name("function") else {
        return;
    };
    if function.kind() != "field_expression" {
        return;
    }
    let Some(field) = function.child_by_field_name("field") else {
        return;
    };
    if node_text(field, source).trim() != "route" {
        return;
    }
    let Some(arguments) = node.child_by_field_name("arguments") else {
        return;
    };
    let args = named_children(arguments);
    let Some(url) = args
        .first()
        .and_then(|arg| string_literal_value(*arg, source, Family::Rust))
    else {
        return;
    };
    let handler = args.get(1).and_then(|arg| rust_route_handler(*arg, source));
    out.push(route_site(
        arguments,
        source,
        url,
        handler,
        RouteFramework::Axum,
    ));
}

/// Handler name of an Axum route argument: `handler`, `module::handler`, or the
/// first argument of a method helper (`get(handler)`). A closure or any other
/// expression has no name and yields `None` (no handler is invented).
fn rust_route_handler(node: Node<'_>, source: &str) -> Option<String> {
    match node.kind() {
        "identifier" => identifier_text(node, source),
        "scoped_identifier" => node
            .child_by_field_name("name")
            .and_then(|name| identifier_text(name, source)),
        "call_expression" => {
            let function = node.child_by_field_name("function")?;
            let helper = match function.kind() {
                "identifier" => identifier_text(function, source)?,
                "field_expression" => {
                    identifier_text(function.child_by_field_name("field")?, source)?
                }
                _ => return None,
            };
            if !AXUM_ROUTE_METHODS.contains(&helper.as_str()) {
                return None;
            }
            let arguments = node.child_by_field_name("arguments")?;
            rust_route_handler(arguments.named_child(0)?, source)
        }
        _ => None,
    }
}

/// Express: `app.get("/x", handler)` / `router.post(…)`.
fn collect_routes_ts(node: Node<'_>, source: &str, out: &mut Vec<RouteSite>) {
    if node.kind() != "call_expression" {
        return;
    }
    let Some(function) = node.child_by_field_name("function") else {
        return;
    };
    if function.kind() != "member_expression" {
        return;
    }
    let Some(object) = function.child_by_field_name("object") else {
        return;
    };
    let Some(property) = function.child_by_field_name("property") else {
        return;
    };
    if !EXPRESS_APP_OBJECTS.contains(&node_text(object, source).trim()) {
        return;
    }
    if !EXPRESS_ROUTE_METHODS.contains(&node_text(property, source).trim()) {
        return;
    }
    let Some(arguments) = node.child_by_field_name("arguments") else {
        return;
    };
    let args = named_children(arguments);
    let Some(url) = args
        .first()
        .and_then(|arg| string_literal_value(*arg, source, Family::Ts))
    else {
        return;
    };
    let handler = args.get(1).and_then(|arg| ts_route_handler(*arg, source));
    out.push(route_site(
        arguments,
        source,
        url,
        handler,
        RouteFramework::Express,
    ));
}

/// Handler name of an Express route argument: `handler` or `module.handler`
/// (last property). A call or an anonymous function has no name → `None`.
fn ts_route_handler(node: Node<'_>, source: &str) -> Option<String> {
    match node.kind() {
        "identifier" => identifier_text(node, source),
        "member_expression" => identifier_text(node.child_by_field_name("property")?, source),
        _ => None,
    }
}

/// Django: `path("x", view)` (only a route in a URLconf: the caller checks the
/// file name, the chunker cannot know the project convention).
fn collect_routes_python(node: Node<'_>, source: &str, out: &mut Vec<RouteSite>) {
    if node.kind() != "call" {
        return;
    }
    let Some(function) = node.child_by_field_name("function") else {
        return;
    };
    if function.kind() != "identifier" || node_text(function, source).trim() != "path" {
        return;
    }
    let Some(arguments) = node.child_by_field_name("arguments") else {
        return;
    };
    let args = named_children(arguments);
    let Some(url) = args
        .first()
        .and_then(|arg| string_literal_value(*arg, source, Family::Python))
    else {
        return;
    };
    let handler = args
        .get(1)
        .and_then(|arg| python_route_handler(*arg, source));
    out.push(route_site(
        arguments,
        source,
        url,
        handler,
        RouteFramework::Django,
    ));
}

/// Handler name of a Django route argument: `view` or `views.view` (last
/// attribute). `include(…)` and other calls mount another URLconf or build a
/// view at import time: no name is invented.
fn python_route_handler(node: Node<'_>, source: &str) -> Option<String> {
    match node.kind() {
        "identifier" => identifier_text(node, source),
        "attribute" => identifier_text(node.child_by_field_name("attribute")?, source),
        _ => None,
    }
}

/// Named children of a node (field-less iteration, like `walk`).
fn named_children(node: Node<'_>) -> Vec<Node<'_>> {
    let mut cursor = node.walk();
    node.named_children(&mut cursor).collect()
}

/// Build one extracted route registration from its AST node.
///
/// `registration` is the arguments node of the registering call, never the
/// whole call expression: in a chained builder (`Router::new().route(A).route
/// (B)`) the call expression starts at the receiver, so its span would be the
/// whole chain for every route and the evidence line would point at the chain
/// start instead of the registration.
fn route_site(
    registration: Node<'_>,
    source: &str,
    url: String,
    handler: Option<String>,
    framework: RouteFramework,
) -> RouteSite {
    let (line_start, line_end) = span(registration);
    RouteSite {
        url,
        handler,
        line_start,
        line_end,
        text: node_text(registration, source).trim_end().to_string(),
        framework,
    }
}

/// Value of a plain string-literal node of `family`; `None` for anything else
/// (a template with substitutions, an f-string, a prefixed raw/byte string, a
/// macro): only a literal names a route.
fn string_literal_value(node: Node<'_>, source: &str, family: Family) -> Option<String> {
    match family {
        // `string_literal` is a plain quoted string; raw strings are a
        // different node kind and are not read.
        Family::Rust => {
            if node.kind() != "string_literal" {
                return None;
            }
            let text = node_text(node, source).trim();
            let inner = text.strip_prefix('"')?.strip_suffix('"')?;
            Some(inner.to_string())
        }
        // `string` covers plain and prefixed strings; `strip_quotes` rejects
        // the prefixed ones (f-string, raw, bytes).
        Family::Python | Family::Ts => {
            if node.kind() != "string" {
                return None;
            }
            strip_quotes(node_text(node, source))
        }
        Family::Go => None,
    }
}

/// Content of a quoted string literal without its delimiters (single, double
/// or triple quotes); `None` when the text is not a plain quoted literal.
fn strip_quotes(text: &str) -> Option<String> {
    let text = text.trim();
    for quote in ["'''", "\"\"\"", "'", "\""] {
        if let Some(inner) = text
            .strip_prefix(quote)
            .and_then(|rest| rest.strip_suffix(quote))
        {
            return Some(inner.to_string());
        }
    }
    None
}

// ── Tauri bridge (Rust command ↔ TS invoke) ───────────────────────────────

/// Collect Tauri bridge sites from the whole tree.
///
/// Rust half: a function annotated `#[tauri::command]` (the command name is
/// the bare function name: Tauri ignores the module path). TS/JS half: a call
/// `invoke('name')` whose first argument is a plain string literal: a command
/// name built at runtime is not known statically and is never recorded.
fn collect_tauri(
    node: Node<'_>,
    source: &str,
    family: Family,
    commands: &mut Vec<TauriCommandSite>,
    invokes: &mut Vec<TauriInvokeSite>,
) {
    match family {
        Family::Rust => collect_tauri_rust(node, source, commands),
        Family::Ts => collect_tauri_ts(node, source, invokes),
        Family::Python | Family::Go => {}
    }
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        collect_tauri(child, source, family, commands, invokes);
    }
}

/// Rust: `#[tauri::command] fn name(...)`.
fn collect_tauri_rust(node: Node<'_>, source: &str, out: &mut Vec<TauriCommandSite>) {
    if node.kind() != "function_item" || !has_tauri_command_attribute(node, source) {
        return;
    }
    let Some(name) = field_name(node, "name", source) else {
        return;
    };
    let (line_start, line_end) = span(node);
    out.push(TauriCommandSite {
        name,
        line_start,
        line_end,
    });
}

/// Whether a Rust function item carries the `#[tauri::command]` attribute.
///
/// Attributes are siblings of the item in the tree, so they are read from the
/// preceding siblings (comments may sit between them). The path is matched
/// literally: `#[tauri::command]`, `#[tauri::command(async)]` and the
/// whitespace form `#[tauri :: command]` are the same marker; `#[command]`
/// imported via `use tauri::command` is a declared limit.
fn has_tauri_command_attribute(node: Node<'_>, source: &str) -> bool {
    let mut sibling = node.prev_sibling();
    while let Some(previous) = sibling {
        match previous.kind() {
            "attribute_item" => {
                if is_tauri_command_attribute(node_text(previous, source)) {
                    return true;
                }
            }
            "line_comment" | "block_comment" => {}
            _ => break,
        }
        sibling = previous.prev_sibling();
    }
    false
}

/// Whether an attribute text is the Tauri command marker.
fn is_tauri_command_attribute(text: &str) -> bool {
    let compact: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    let Some(rest) = compact.strip_prefix("#[") else {
        return false;
    };
    rest.split(['(', ']']).next().unwrap_or("") == "tauri::command"
}

/// TS/JS: `invoke('name')` with a literal first argument.
fn collect_tauri_ts(node: Node<'_>, source: &str, out: &mut Vec<TauriInvokeSite>) {
    if node.kind() != "call_expression" {
        return;
    }
    let Some(function) = node.child_by_field_name("function") else {
        return;
    };
    if function.kind() != "identifier" || node_text(function, source).trim() != "invoke" {
        return;
    }
    let Some(arguments) = node.child_by_field_name("arguments") else {
        return;
    };
    let Some(command) = arguments
        .named_child(0)
        .and_then(|argument| string_literal_value(argument, source, Family::Ts))
    else {
        return;
    };
    if command.is_empty() {
        return;
    }
    out.push(TauriInvokeSite {
        command,
        line: node.start_position().row + 1,
    });
}

/// Emit an item whose name is its `name` field.
fn emit_named<'t>(
    node: Node<'t>,
    source: &str,
    kind: &'static str,
    doc: &[Node<'t>],
    out: &mut Vec<SymbolChunk>,
) {
    if let Some(name) = field_name(node, "name", source) {
        emit(node, source, kind, name, doc, out);
    }
}

/// Push one symbol: exact span from the definition node, payload = doc
/// comments (when present) + verbatim source text.
fn emit<'t>(
    node: Node<'t>,
    source: &str,
    kind: &'static str,
    name: String,
    doc: &[Node<'t>],
    out: &mut Vec<SymbolChunk>,
) {
    let (def_start, line_end) = span(node);
    let body = node_text(node, source).trim_end();
    let (line_start, text) = match doc_text(doc, source) {
        Some((doc_start, doc)) => (doc_start, format!("{doc}\n{body}")),
        None => (def_start, body.to_string()),
    };
    out.push(SymbolChunk {
        name,
        kind,
        line_start,
        line_end,
        text,
    });
}

/// 1-based `(first line, last line)` of a node. `end_position` is exclusive,
/// so a node ending at column 0 of the next row ends on the previous line.
fn span(node: Node<'_>) -> (usize, usize) {
    let start = node.start_position();
    let end = node.end_position();
    let start_line = start.row + 1;
    let end_line = if end.column == 0 && end.row > start.row {
        end.row
    } else {
        end.row + 1
    };
    (start_line, end_line.max(start_line))
}

/// Joined text of the pending doc-comment nodes, with the line it starts on.
fn doc_text(doc: &[Node<'_>], source: &str) -> Option<(usize, String)> {
    let first = doc.first()?;
    let text = doc
        .iter()
        .map(|node| node_text(*node, source).trim_end())
        .collect::<Vec<_>>()
        .join("\n");
    Some((first.start_position().row + 1, text))
}

/// Comment node kinds of the three grammars.
fn is_comment(node: Node<'_>) -> bool {
    matches!(
        node.kind(),
        "line_comment" | "block_comment" | "comment" | "doc_comment"
    )
}

/// Text of a `name`-style field.
fn field_name(node: Node<'_>, field: &str, source: &str) -> Option<String> {
    let child = node.child_by_field_name(field)?;
    child.utf8_text(source.as_bytes()).ok().map(str::to_string)
}

/// Verbatim source text of a node.
fn node_text<'a>(node: Node<'_>, source: &'a str) -> &'a str {
    node.utf8_text(source.as_bytes()).unwrap_or("")
}

/// Bare self type of an `impl` header: `impl<T> Foo<T>` → `Foo`,
/// `impl Trait for &mut Bar` → `Bar`, `impl fmt::Display` → `Display`.
fn type_name(node: Node<'_>, source: &str) -> Option<String> {
    match node.kind() {
        "type_identifier" | "identifier" | "primitive_type" => {
            Some(node_text(node, source).to_string())
        }
        "generic_type" | "reference_type" | "pointer_type" | "array_type" | "slice_type"
        | "tuple_type" | "dynamic_type" => node
            .child_by_field_name("type")
            .or_else(|| node.named_child(0))
            .and_then(|inner| type_name(inner, source)),
        "scoped_type_identifier" | "scoped_identifier" => {
            let mut cursor = node.walk();
            let last = node
                .named_children(&mut cursor)
                .filter(|child| matches!(child.kind(), "type_identifier" | "identifier"))
                .last();
            last.and_then(|last| type_name(last, source))
        }
        _ => {
            let mut cursor = node.walk();
            let found = node
                .named_children(&mut cursor)
                .find_map(|child| type_name(child, source));
            found
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{extract_symbols_for_lang, extract_symbols_python, extract_symbols_typescript};

    fn pairs(chunks: &[SymbolChunk]) -> Vec<(&'static str, &str)> {
        chunks.iter().map(|c| (c.kind, c.name.as_str())).collect()
    }

    // ── Rust ────────────────────────────────────────────────────────────────

    #[test]
    fn rust_impl_and_trait_blocks_yield_typed_methods() {
        let src = "impl<T> Foo<T>\nwhere\n    T: Clone,\n{\n    fn m(&self) {}\n}\n\nimpl Greet for &mut Bar {\n    fn n(&self) {}\n}\n\npub trait Greet {\n    fn greet(&self);\n    fn provided(&self) {}\n}\n";
        let chunks = extract_symbols_ts(src, "rust").expect("rust grammar parses");
        assert_eq!(
            pairs(&chunks),
            vec![
                ("method", "Foo::m"),
                ("method", "Bar::n"),
                // FIND-1098: the trait itself is a symbol now (an `implements`
                // edge needs a node to point at).
                ("trait", "Greet"),
                ("method", "Greet::greet"),
                ("method", "Greet::provided"),
            ]
        );
    }

    #[test]
    fn rust_item_kinds_match_the_scanner_vocabulary() {
        let src = "pub struct S;\npub enum E { A }\npub union U { f: u8 }\npub mod inner { pub fn nested() {} }\npub const C: u8 = 1;\npub static ST: u8 = 1;\npub type T = u8;\npub fn free() {}\n";
        let chunks = extract_symbols_ts(src, "rust").expect("rust grammar parses");
        assert_eq!(
            pairs(&chunks),
            vec![
                ("struct", "S"),
                ("enum", "E"),
                ("union", "U"),
                ("mod", "inner"),
                ("fn", "nested"),
                ("const", "C"),
                ("static", "ST"),
                ("type", "T"),
                ("fn", "free"),
            ]
        );
    }

    #[test]
    fn rust_spans_are_exact_not_clamped_to_eof() {
        let src = "fn a() {}\n\n\nfn b() {\n    let x = 1;\n}\n\n";
        let chunks = extract_symbols_ts(src, "rust").expect("rust grammar parses");
        assert_eq!((chunks[0].line_start, chunks[0].line_end), (1, 1));
        assert_eq!(
            (chunks[1].line_start, chunks[1].line_end),
            (4, 6),
            "span ends at the item's own closing brace, not at EOF"
        );
    }

    #[test]
    fn rust_strings_and_comments_do_not_produce_symbols() {
        let src = "// fn ghost() {}\nconst S: &str = \"fn fake() {}\";\nfn real() {}\n";
        let chunks = extract_symbols_ts(src, "rust").expect("rust grammar parses");
        assert_eq!(pairs(&chunks), vec![("const", "S"), ("fn", "real")]);
    }

    #[test]
    fn doc_comments_are_attached_to_the_symbol_payload() {
        let src = "/// Does things.\n#[inline]\npub fn documented() {\n    1\n}\n";
        let chunks = extract_symbols_ts(src, "rust").expect("rust grammar parses");
        assert_eq!(chunks.len(), 1);
        assert!(
            chunks[0].text.contains("Does things."),
            "doc comment must ride in the payload: {:?}",
            chunks[0].text
        );
        assert_eq!(chunks[0].line_start, 1, "the chunk span starts at the doc");
        assert_eq!(chunks[0].line_end, 5);
    }

    // ── Python ──────────────────────────────────────────────────────────────

    #[test]
    fn python_class_methods_are_qualified_and_nested_defs_do_not_leak() {
        let src = "class Calculator:\n    def __init__(self):\n        self.val = 0\n\n    def add(self, a, b):\n        return a + b\n\ndef compute():\n    calc = Calculator()\n    return calc.add(1, 2)\n";
        let chunks = extract_symbols_ts(src, "python").expect("python grammar parses");
        assert_eq!(
            pairs(&chunks),
            vec![
                ("class", "Calculator"),
                ("method", "Calculator::__init__"),
                ("method", "Calculator::add"),
                ("def", "compute"),
            ]
        );
    }

    #[test]
    fn python_spans_are_exact() {
        let src = "def first():\n    pass\n\ndef second():\n    pass\n";
        let chunks = extract_symbols_ts(src, "python").expect("python grammar parses");
        assert_eq!((chunks[0].line_start, chunks[0].line_end), (1, 2));
        assert_eq!((chunks[1].line_start, chunks[1].line_end), (4, 5));
    }

    #[test]
    fn python_strings_and_comments_do_not_produce_false_symbols() {
        let src = "s = \"\"\"\ndef fake():\n    pass\n\"\"\"\n\n# class Ghost:\n# def ghost():\n\ndef real():\n    pass\n";
        let chunks = extract_symbols_ts(src, "python").expect("python grammar parses");
        assert_eq!(pairs(&chunks), vec![("def", "real")]);
        // The legacy scanner does emit the string's false symbol: this test
        // discriminates the tree-sitter path from the fallback.
        assert!(
            extract_symbols_python(src).iter().any(|c| c.name == "fake"),
            "scanner is expected to be fooled by the triple-quoted string"
        );
    }

    // ── TypeScript / TSX ────────────────────────────────────────────────────

    const TS_SRC: &str = "export interface Config {\n    port: number;\n}\n\nexport type PortType = number;\n\nexport class Server {\n    start(): void {}\n    constructor() {}\n}\n\nexport function createServer(config: Config): Server {\n    return new Server();\n}\n\nexport const run = () => {\n    createServer({ port: 8080 });\n};\n";

    #[test]
    fn typescript_symbols_keep_the_scanner_vocabulary() {
        let chunks = extract_symbols_ts(TS_SRC, "typescript").expect("ts grammar parses");
        assert_eq!(
            pairs(&chunks),
            vec![
                ("interface", "Config"),
                ("type", "PortType"),
                ("class", "Server"),
                ("method", "Server::start"),
                ("function", "createServer"),
                ("function", "run"),
            ],
            "constructor stays out, like the scanner"
        );
        assert_eq!((chunks[3].line_start, chunks[3].line_end), (8, 8));
    }

    #[test]
    fn typescript_template_literals_and_block_comments_do_not_produce_false_symbols() {
        let src = "/*\nfunction ghost() {}\nclass Ghost {}\n*/\nconst s = `\nfunction fake() {}\n`;\n\nexport function real() {}\n";
        let chunks = extract_symbols_ts(src, "typescript").expect("ts grammar parses");
        assert_eq!(pairs(&chunks), vec![("function", "real")]);
        assert!(
            extract_symbols_typescript(src)
                .iter()
                .any(|c| c.name == "ghost" || c.name == "fake"),
            "scanner is expected to be fooled by the block comment / template literal"
        );
    }

    #[test]
    fn tsx_grammar_is_used_for_tsx_sources() {
        let src =
            "export function App(): JSX.Element {\n    return <div>function fake() {}</div>;\n}\n";
        let chunks = extract_symbols_ts(src, "tsx").expect("tsx grammar parses JSX");
        assert_eq!(pairs(&chunks), vec![("function", "App")]);
    }

    // ── Go ─────────────────────────────────────────────────────────────────

    const GO_SRC: &str = "package demo\n\n// Server handles requests.\ntype Server struct {\n\taddr string\n}\n\nfunc (s *Server) Start() error {\n\treturn nil\n}\n\nfunc NewServer() *Server {\n\treturn &Server{}\n}\n\ntype Handler interface {\n\tHandle()\n}\n";

    #[test]
    fn go_symbols_extract_functions_methods_and_types() {
        let chunks = extract_symbols_ts(GO_SRC, "go").expect("go grammar parses");
        assert_eq!(
            pairs(&chunks),
            vec![
                ("struct", "Server"),
                ("method", "Server::Start"),
                ("fn", "NewServer"),
                ("interface", "Handler"),
            ]
        );
    }

    #[test]
    fn go_spans_are_exact() {
        let src = "package demo\n\ntype Server struct {\n\taddr string\n}\n\nfunc (s *Server) Start() error {\n\treturn nil\n}\n";
        let chunks = extract_symbols_ts(src, "go").expect("go grammar parses");
        assert_eq!((chunks[0].line_start, chunks[0].line_end), (3, 5));
        assert_eq!((chunks[1].line_start, chunks[1].line_end), (7, 9));
    }

    #[test]
    fn go_strings_and_comments_do_not_produce_false_symbols() {
        let src = "package demo\n\n// func ghost() {}\n\nvar s = \"func fake() {}\"\n\nvar raw = `func rawFake() {}`\n\nfunc real() {}\n";
        let chunks = extract_symbols_ts(src, "go").expect("go grammar parses");
        assert_eq!(pairs(&chunks), vec![("fn", "real")]);
    }

    #[test]
    fn go_calls_come_from_the_ast_and_carry_the_selector_receiver() {
        let src = "package demo\n\nfunc f() {\n\tsrv.Run()\n\thelper()\n}\n";
        assert_eq!(
            call_pairs(&calls_of(src, "go")),
            vec![("Run", Some("srv")), ("helper", None)]
        );
    }

    // ── Fallback ───────────────────────────────────────────────────────────

    #[test]
    fn unparseable_source_falls_back_to_the_line_scanner() {
        // `let = ;` is a syntax error: the tree carries ERROR and the
        // tree-sitter path declines, so the scanner's symbols survive.
        let src = "pub fn f() {\n    let = ;\n}\npub fn g() {}\n";
        assert!(
            extract_symbols_ts(src, "rust").is_none(),
            "an ERROR tree must decline"
        );
        let names: Vec<String> = extract_symbols_for_lang(src, "rust")
            .into_iter()
            .map(|c| c.name)
            .collect();
        assert!(
            names.contains(&"f".to_string()) && names.contains(&"g".to_string()),
            "fallback keeps symbols: {names:?}"
        );
    }

    #[test]
    fn unknown_language_declines_to_the_fallback() {
        assert!(extract_symbols_ts("def f(): pass", "cobol").is_none());
        assert!(!extract_symbols_for_lang("pub fn f() {}\n", "cobol").is_empty());
    }

    #[test]
    fn empty_source_parses_to_no_symbols() {
        assert_eq!(extract_symbols_ts("", "rust"), Some(vec![]));
    }

    // ── Call sites ────────────────────────────────────────────────────────

    fn call_pairs(calls: &[CallSite]) -> Vec<(&str, Option<&str>)> {
        calls
            .iter()
            .map(|call| (call.callee.as_str(), call.receiver.as_deref()))
            .collect()
    }

    fn calls_of(source: &str, lang: &str) -> Vec<CallSite> {
        extract_ts(source, lang).expect("grammar parses").calls
    }

    #[test]
    fn rust_calls_come_from_the_ast_not_comments_or_strings() {
        let src = "// ghost();\nconst S: &str = \"ghost()\";\nfn real() {\n    helper();\n}\n";
        assert_eq!(call_pairs(&calls_of(src, "rust")), vec![("helper", None)]);
    }

    #[test]
    fn rust_method_calls_carry_their_receiver() {
        let src = "impl Foo {\n    fn a(&self) {\n        self.b();\n        Foo::c();\n        x.d();\n    }\n}\n";
        assert_eq!(
            call_pairs(&calls_of(src, "rust")),
            vec![("b", Some("self")), ("c", Some("Foo")), ("d", Some("x")),]
        );
    }

    #[test]
    fn rust_macro_invocations_are_not_calls() {
        // A real call in the same body: the test discriminates (it fails if
        // the macro is ever read as a call, and if calls are not read at all).
        let src = "fn f() {\n    mac!();\n    println!(\"{}\", 1);\n    real();\n}\n";
        assert_eq!(call_pairs(&calls_of(src, "rust")), vec![("real", None)]);
    }

    #[test]
    fn python_calls_carry_the_attribute_receiver() {
        let src = "class C:\n    def m(self):\n        self.n()\n        helper()\n";
        assert_eq!(
            call_pairs(&calls_of(src, "python")),
            vec![("n", Some("self")), ("helper", None)]
        );
    }

    #[test]
    fn typescript_calls_carry_the_member_object() {
        let src = "function f() {\n    x.foo();\n    bar();\n    this.baz();\n}\n";
        assert_eq!(
            call_pairs(&calls_of(src, "typescript")),
            vec![("foo", Some("x")), ("bar", None), ("baz", Some("this"))]
        );
    }

    // ── Routes ────────────────────────────────────────────────────────────

    fn routes_of(source: &str, lang: &str) -> Vec<RouteSite> {
        extract_ts(source, lang).expect("grammar parses").routes
    }

    #[test]
    fn axum_routes_come_from_route_calls() {
        let src = "fn app() {\n    Router::new().route(\"/users\", get(list_users));\n}\n";
        let routes = routes_of(src, "rust");
        assert_eq!(routes.len(), 1, "{routes:?}");
        assert_eq!(routes[0].url, "/users");
        assert_eq!(routes[0].handler.as_deref(), Some("list_users"));
        assert_eq!(routes[0].framework, RouteFramework::Axum);
        assert_eq!((routes[0].line_start, routes[0].line_end), (2, 2));
    }

    #[test]
    fn express_routes_come_from_app_method_calls() {
        let src = "app.get(\"/users\", listUsers);\nrouter.post(\"/users\", createUser);\n";
        let routes = routes_of(src, "typescript");
        assert_eq!(routes.len(), 2, "{routes:?}");
        assert_eq!(routes[0].url, "/users");
        assert_eq!(routes[0].handler.as_deref(), Some("listUsers"));
        assert_eq!(routes[0].framework, RouteFramework::Express);
        assert_eq!(routes[1].handler.as_deref(), Some("createUser"));
    }

    #[test]
    fn django_routes_come_from_path_calls() {
        let src = "urlpatterns = [\n    path(\"users/\", views.user_list),\n    path(\"admin/\", admin.site.urls),\n]\n";
        let routes = routes_of(src, "python");
        assert_eq!(routes.len(), 2, "{routes:?}");
        assert_eq!(routes[0].url, "users/");
        assert_eq!(routes[0].handler.as_deref(), Some("user_list"));
        assert_eq!(routes[0].framework, RouteFramework::Django);
        assert_eq!(routes[1].handler.as_deref(), Some("urls"));
    }

    #[test]
    fn chained_axum_routes_each_span_their_own_registration() {
        // The call expression of a chained builder starts at the receiver:
        // a route's span must come from its own arguments, not the chain.
        let src = "fn app() {\n    Router::new()\n        .route(\"/a\", get(a))\n        .route(\"/b\", get(b));\n}\n";
        let routes = routes_of(src, "rust");
        assert_eq!(routes.len(), 2, "{routes:?}");
        assert_eq!(routes[0].line_start, 3, "{routes:?}");
        assert_eq!(routes[1].line_start, 4, "{routes:?}");
        assert!(
            !routes[1].text.contains("/a"),
            "each route carries only its own registration: {:?}",
            routes[1].text
        );
    }

    #[test]
    fn dynamic_route_paths_are_not_routes() {
        // format! in Rust, a template with a substitution in TS, an f-string
        // in Python: no literal URL, so no route is invented.
        assert!(routes_of(
            "fn app() { Router::new().route(format!(\"/{}\", x), get(h)); }\n",
            "rust"
        )
        .is_empty());
        assert!(routes_of("app.get(`/users/${id}`, handler);\n", "typescript").is_empty());
        assert!(routes_of("path(f\"users/{id}/\", view)\n", "python").is_empty());
    }

    #[test]
    fn unrelated_calls_are_not_routes() {
        // `cache.get('k', default)` is a member call, not an Express app.
        assert!(routes_of("cache.get(\"/k\", fallback);\n", "typescript").is_empty());
        // A `.route` on something that is not a method call is not a route.
        assert!(routes_of("fn f() { let route = 1; }\n", "rust").is_empty());
        // Django `path()` is recognized by the chunker in any Python file: the
        // URLconf (file name) restriction belongs to the indexer, which knows
        // the path (asserted in `django_urlconf_route_symbol_handles_its_view`).
        assert_eq!(
            routes_of("path(\"/tmp\", base)\n", "python")[0].framework,
            RouteFramework::Django
        );
    }

    // ── Tauri bridge ─────────────────────────────────────────────────────

    fn tauri_of(source: &str, lang: &str) -> (Vec<TauriCommandSite>, Vec<TauriInvokeSite>) {
        let extraction = extract_ts(source, lang).expect("grammar parses");
        (extraction.tauri_commands, extraction.tauri_invokes)
    }

    #[test]
    fn tauri_command_attribute_is_detected_on_rust_functions() {
        let src = "#[tauri::command]\nfn greet() {}\n\n#[tauri::command(async)]\nasync fn save() {}\n\n#[tauri :: command]\nfn spaced() {}\n\n#[test]\nfn not_a_command() {}\n\nfn plain() {}\n";
        let (commands, invokes) = tauri_of(src, "rust");
        assert_eq!(
            commands.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(),
            vec!["greet", "save", "spaced"],
            "only functions annotated with the literal tauri::command path"
        );
        assert_eq!(
            (commands[0].line_start, commands[0].line_end),
            (2, 2),
            "the site spans the annotated function"
        );
        assert!(invokes.is_empty(), "no invoke in a Rust source");
    }

    #[test]
    fn tauri_invoke_with_a_literal_records_the_command() {
        let src = "invoke('greet');\ninvoke(\"save\", { value: 1 });\n";
        let (commands, invokes) = tauri_of(src, "typescript");
        assert!(commands.is_empty(), "no Rust command in a TS source");
        assert_eq!(
            invokes
                .iter()
                .map(|i| (i.command.as_str(), i.line))
                .collect::<Vec<_>>(),
            vec![("greet", 1), ("save", 2)]
        );
    }

    #[test]
    fn tauri_invoke_with_a_dynamic_argument_is_not_recorded() {
        let src =
            "invoke(cmd);\ninvoke(`greet`);\ninvoke('a' + b);\ninvoke('');\nfetch('greet');\n";
        let (_, invokes) = tauri_of(src, "typescript");
        assert!(
            invokes.is_empty(),
            "only a non-empty plain string literal names a command: {invokes:?}"
        );
    }
}
