//! A third-party extension that uses the extension API ux-twig-component
//! needs.
//!
//! Tags whose statement nodes the extension compiles, an embedded
//! template with an index of its own, a `Lexer` subclass, and a
//! function that reads the templates on the call stack
//! ([`crate::extension_api::backtrace`]) and one that reads the line of
//! the template that is rendering ([`crate::extension_api::template_line`]). The same
//! extension in PHP is in `oracle/recorders/twig_extension_api.php`,
//! which records `tests/data/extension_api.json` from the sets of
//! `tests/data/extension_api_templates.json`; `tests/extension_api_test.rs`
//! renders them. The build script includes this file too.
//!
//! Upstream: none

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::fmt::Write as _;
use std::rc::Rc;

use php2rs_compatibility_tools::value::value::{PhpObject, new_object};
use php2rs_compatibility_tools::value::{PhpArray, Thrown};
use twig::compiler::{Compiler, byte_lit};
use twig::extension::Extension;
use twig::interpreter::{Expression, Interpreter, Statement};
use twig::lexer::{Lexer, LexerOverride};
use twig::node::statement::{extension_node, extension_output_node};
use twig::parser::{EndTest, Parser};
use twig::token::{Token, TokenType};
use twig::token_parser::{TokenParser, line_of};
use twig::token_stream::TokenStream;
use twig::util::callable_arguments::Parameter;
use twig::{Attr, Error, Key, Node, Source, TwigCallable, runtime as rt};

/// The extension's PHP class.
pub const EXTENSION: &str = "ExtensionApiExtension";

/// `ExtensionApiExtension`: the `shout`, `defaults` and `frame` tags.
#[derive(Default)]
pub struct ExtensionApiExtension {
    frame: Rc<FrameTokenParser>,
    /// What the closures of the extension count.
    steps: Rc<Cell<i64>>,
}

impl ExtensionApiExtension {
    /// `$this->steps += $by`, and a text with the new count.
    fn step(&self, text_first: bool) -> impl Fn(&rt::Call<'_>, Vec<rt::Value>) -> rt::R + 'static {
        let steps = Rc::clone(&self.steps);
        move |_call, arguments| {
            let (by, text) = match arguments.as_slice() {
                [text, by] if text_first => (by, text),
                [by, text] => (by, text),
                _ => return Err(Error::logic("The defaults are missing.")),
            };
            steps.set(steps.get() + rt::ops::to_int(by));
            let text = rt::bytes(text)?;
            Ok(rt::s(
                &[&text[..], steps.get().to_string().as_bytes()].concat(),
            ))
        }
    }

    /// `step_all()`: it gets the arguments that no parameter takes in one
    /// array.
    fn step_all(&self) -> impl Fn(&rt::Call<'_>, Vec<rt::Value>) -> rt::R + 'static {
        let steps = Rc::clone(&self.steps);
        move |_call, arguments| {
            let prefix = rt::bytes(arguments.first().unwrap_or(&rt::Value::Null))?;
            let mut keys = Vec::new();
            if let Some(rt::Value::Array(all)) = arguments.get(1) {
                for (key, by) in all {
                    steps.set(steps.get() + rt::ops::to_int(by));
                    keys.push(String::from_utf8_lossy(&key.bytes()).into_owned());
                }
            }
            let end = format!("{}{}", steps.get(), keys.join(","));
            Ok(rt::s(&[&prefix[..], end.as_bytes()].concat()))
        }
    }

    /// `tag_*()`: it reads the context, which PHP gives as the first
    /// argument.
    fn tag(&self) -> impl Fn(&rt::Call<'_>, Vec<rt::Value>) -> rt::R + 'static {
        let steps = Rc::clone(&self.steps);
        move |call, arguments| {
            let [tag, text] = arguments.as_slice() else {
                return Err(Error::logic("The defaults are missing."));
            };
            let (tag, text) = (rt::bytes(tag)?, rt::bytes(text)?);
            let (tag, text) = (
                String::from_utf8_lossy(&tag),
                String::from_utf8_lossy(&text),
            );
            let x = rt::bytes(&rt::get(call.context, b"x"))?;
            let x = String::from_utf8_lossy(&x);
            let steps = steps.get();
            Ok(rt::s(format!("<{tag}>{text}{x}{steps}</{tag}>").as_bytes()))
        }
    }
}

impl Extension for ExtensionApiExtension {
    fn name(&self) -> &'static str {
        EXTENSION
    }

    fn token_parsers(&self) -> Vec<Rc<dyn TokenParser>> {
        vec![
            Rc::new(ShoutTokenParser),
            Rc::new(DefaultsTokenParser),
            self.frame.clone(),
            Rc::new(LeaveTokenParser("leave")),
            Rc::new(LeaveTokenParser("skip")),
        ]
    }

    fn functions(&self) -> Vec<TwigCallable> {
        vec![
            TwigCallable::function("backtrace", Some("{closure}"))
                .rust("::twig_integration::extension_api::backtrace", Vec::new()),
            TwigCallable::function("template_line", Some("{closure}")).rust(
                "::twig_integration::extension_api::template_line",
                Vec::new(),
            ),
            // Without the name of a PHP callable.
            TwigCallable::function("repeat", None)
                .rust(
                    "::twig_integration::extension_api::repeat",
                    repeat_parameters(),
                )
                .with_defaults(),
            TwigCallable::function("step", None)
                .by_name(
                    vec![
                        Parameter::with_default("by", Attr::Int(1)),
                        Parameter::with_default("prefix", Attr::Str(b"n".to_vec())),
                    ],
                    self.step(false),
                )
                .with_defaults(),
            TwigCallable::function("step_all", None)
                .by_name(
                    vec![
                        Parameter::required("prefix"),
                        Parameter::array_default("by"),
                    ],
                    self.step_all(),
                )
                .variadic(),
            TwigCallable::function("tag_*", None)
                .by_name(
                    vec![
                        Parameter::required("context"),
                        Parameter::required("tag"),
                        Parameter::with_default("text", Attr::Str(b"-".to_vec())),
                    ],
                    self.tag(),
                )
                .with_defaults()
                .needs_context()
                .safe(&["html"]),
            TwigCallable::function("fail", None)
                .by_name(vec![Parameter::required("kind")], |_call, arguments| {
                    fail(&arguments)
                }),
            TwigCallable::function("caught", None)
                .by_name(
                    vec![Parameter::required("twig"), Parameter::required("template")],
                    |call, arguments| caught(call, &arguments),
                )
                .needs_environment(),
            TwigCallable::function("nested", None)
                .by_name(
                    vec![Parameter::required("twig"), Parameter::required("template")],
                    |call, arguments| nested(call, &arguments),
                )
                .needs_environment(),
        ]
    }

    fn tests(&self) -> Vec<TwigCallable> {
        let steps = Rc::clone(&self.steps);
        vec![TwigCallable::test("steps", None).by_name(
            vec![Parameter::required("steps")],
            move |_call, arguments| {
                let count = arguments.first().map(rt::ops::to_int);
                Ok(rt::Value::Bool(count == Some(steps.get())))
            },
        )]
    }

    fn filters(&self) -> Vec<TwigCallable> {
        vec![
            TwigCallable::filter("repeat", None)
                .rust(
                    "::twig_integration::extension_api::repeat",
                    repeat_parameters(),
                )
                .with_defaults(),
            TwigCallable::filter("step", None)
                .by_name(
                    vec![
                        Parameter::required("text"),
                        Parameter::with_default("by", Attr::Int(1)),
                    ],
                    self.step(true),
                )
                .with_defaults(),
        ]
    }

    fn compile_statement(&self, compiler: &mut Compiler<'_>, node: &Node) -> Result<(), Error> {
        match node.attr_bytes("class").as_deref() {
            Some(b"ShoutNode") => compile_shout(compiler, node),
            Some(b"DefaultsNode") => compile_defaults(compiler, node),
            Some(b"FrameNode") => compile_frame(compiler, node),
            Some(b"LeaveNode") => compile_leave(compiler, node),
            _ => Err(Error::logic("Not a node of ExtensionApiExtension.")),
        }
    }

    fn interpret_statement(
        &self,
        interpreter: &mut Interpreter<'_>,
        node: &Node,
    ) -> Result<Statement, Error> {
        match node.attr_bytes("class").as_deref() {
            Some(b"ShoutNode") => interpret_shout(interpreter, node),
            Some(b"DefaultsNode") => interpret_defaults(interpreter, node),
            Some(b"FrameNode") => interpret_frame(interpreter, node),
            Some(b"LeaveNode") => interpret_leave(interpreter, node),
            _ => Err(Error::logic("Not a node of ExtensionApiExtension.")),
        }
    }
}

/// `ShopError`: an application's own error below one of Twig's.
#[derive(Debug)]
struct ShopError {
    message: &'static str,
    line: i64,
}

impl ShopError {
    fn thrown(message: &'static str, line: i64) -> Thrown {
        Thrown::new("ShopError", message, 0).with_object(new_object(Self { message, line }))
    }
}

impl PhpObject for ShopError {
    fn class(&self) -> &'static str {
        "ShopError"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        [
            "ShopError",
            "Twig\\Error\\RuntimeError",
            "Twig\\Error\\Error",
        ]
        .contains(&class)
    }

    fn call_method(&self, name: &str, _: &[rt::Value]) -> Option<Result<rt::Value, Thrown>> {
        match name {
            "getMessage" | "getRawMessage" => Some(Ok(rt::s(self.message.as_bytes()))),
            "getTemplateLine" => Some(Ok(rt::Value::Int(self.line))),
            _ => None,
        }
    }
}

/// `fail()`: what PHP code throws.
fn fail(arguments: &[rt::Value]) -> rt::R {
    let kind = rt::bytes(arguments.first().unwrap_or(&rt::Value::Null))?;
    let thrown = match &kind[..] {
        b"own" => ShopError::thrown("Broken.", -1),
        b"own_line" => ShopError::thrown("Broken.", 7),
        _ => Thrown::new("RangeException", "Outer", 3)
            .append_previous(ShopError::thrown("Inner", -1)),
    };
    Err(Error::from(thrown))
}

/// `caught()`: each exception that the template gives to PHP code.
fn caught(call: &rt::Call<'_>, arguments: &[rt::Value]) -> rt::R {
    let template = rt::bytes(arguments.first().unwrap_or(&rt::Value::Null))?;
    let output = call
        .env
        .create_template(&template, Some(b"nested"))
        .and_then(|template| template.render(call.env, rt::Context::new()));
    let error = match output {
        Ok(output) => return Ok(rt::s(&output)),
        Err(error) => error,
    };
    let mut out = Vec::new();
    let mut next = Some(error.to_thrown());
    while let Some(thrown) = next {
        let ask = |method: &str| thrown.object.as_ref()?.call_method(method, &[])?.ok();
        let is_a = |class: &str| {
            let object = thrown.object.as_ref();
            object.is_some_and(|object| object.instance_of(class))
        };
        let line = match ask("getTemplateLine") {
            Some(rt::Value::Int(line)) => line.to_string(),
            _ => "x".to_owned(),
        };
        let kind = if is_a("Twig\\Error\\RuntimeError") {
            "runtime"
        } else {
            "other"
        };
        out.push(format!(
            "{} {} {} {line} {kind}",
            thrown.class,
            without_hash(&thrown.message.to_string_lossy()),
            thrown.code
        ));
        next = thrown.previous.map(|previous| *previous);
    }
    Ok(rt::s(out.join(" < ").as_bytes()))
}

/// The name of a template made from a string has a hash.
fn without_hash(message: &str) -> String {
    match message.split_once(" (string template ") {
        Some((before, after)) => {
            let after = after.split_once(')').map_or("", |(_, after)| after);
            format!("{before}{after}")
        }
        None => message.to_owned(),
    }
}

/// `nested()`: a service that renders another template.
fn nested(call: &rt::Call<'_>, arguments: &[rt::Value]) -> rt::R {
    let name = rt::bytes(arguments.first().unwrap_or(&rt::Value::Null))?;
    match call.env.render(&name, rt::Context::new()) {
        Ok(output) => Ok(rt::s(&output)),
        Err(error) => Err(Error::from(error.to_thrown())),
    }
}

/// `string $text, string $suffix = '!', int $times = 2, ?string $end = null`.
fn repeat_parameters() -> Vec<Parameter> {
    vec![
        Parameter::required("text"),
        Parameter::with_default("suffix", Attr::Str(b"!".to_vec())),
        Parameter::with_default("times", Attr::Int(2)),
        Parameter::optional_null("end"),
    ]
}

/// `ShoutTokenParser`: `{% shout %}...{% endshout %}`.
pub struct ShoutTokenParser;

impl TokenParser for ShoutTokenParser {
    fn parse(&self, parser: &mut Parser<'_>, token: &Token) -> Result<Node, Error> {
        parser.stream_mut().expect(TokenType::BlockEnd)?;
        let body = parser.subparse(
            Some(EndTest::new("shout", |t| t.test_name(b"endshout"))),
            true,
        )?;
        parser.stream_mut().expect(TokenType::BlockEnd)?;
        Ok(extension_output_node(
            EXTENSION,
            "ShoutNode",
            vec![("body", body)],
            Vec::new(),
            line(token),
        ))
    }

    fn tag(&self) -> &'static str {
        "shout"
    }
}

/// `ShoutNode::compile()`: the body captured, then printed in upper case
/// (`strtoupper()` changes ASCII letters only).
fn compile_shout(compiler: &mut Compiler<'_>, node: &Node) -> Result<(), Error> {
    compiler.add_debug_info(node);
    let body = compiler.capture(&node.get_node("body")?)?;
    compiler.write_line(&format!(
        "{{ let __shout = rt::bytes(&{body})?; out.extend_from_slice(&__shout.to_ascii_uppercase()); }}"
    ));
    Ok(())
}

/// [`compile_shout`] for a template that is read at run time.
fn interpret_shout(interpreter: &mut Interpreter<'_>, node: &Node) -> Result<Statement, Error> {
    let line = interpreter.debug_info(node);
    let body = interpreter.capture(&node.get_node("body")?)?;
    Ok(Statement::new(move |frame| {
        frame.set_line(line);
        let shout = rt::bytes(&body.eval(frame)?)?;
        frame.out.extend_from_slice(&shout.to_ascii_uppercase());
        Ok(())
    }))
}

/// `LeaveTokenParser`: `{% leave 2 %}` is PHP's `break 2`, `{% skip %}` its
/// `continue`, as in `squirrelphp/twig-php-syntax`.
pub struct LeaveTokenParser(pub &'static str);

impl TokenParser for LeaveTokenParser {
    fn parse(&self, parser: &mut Parser<'_>, token: &Token) -> Result<Node, Error> {
        let levels = parser.stream_mut().next_if(TokenType::Number)?;
        let levels = levels.map_or(1, |levels| {
            let levels = String::from_utf8_lossy(&levels.value_bytes()).into_owned();
            levels.parse().unwrap_or(1)
        });
        parser.stream_mut().expect(TokenType::BlockEnd)?;
        let attributes = vec![
            ("levels", Attr::Int(levels)),
            ("skip", Attr::Bool(self.0 == "skip")),
        ];
        Ok(extension_node(
            EXTENSION,
            "LeaveNode",
            Vec::new(),
            attributes,
            line(token),
        ))
    }

    fn tag(&self) -> &'static str {
        self.0
    }
}

/// The `$levels` of a `LeaveNode`.
fn levels_of(node: &Node) -> usize {
    let levels = node.attr("levels").and_then(|levels| levels.as_int());
    usize::try_from(levels.unwrap_or(1)).unwrap_or(1)
}

/// [`compile_leave`] for a template that is read at run time.
fn interpret_leave(interpreter: &mut Interpreter<'_>, node: &Node) -> Result<Statement, Error> {
    let line = interpreter.debug_info(node);
    let skip = node.attr_true("skip");
    let start = Statement::new(move |frame| {
        frame.set_line(line);
        if skip {
            rt::loop_next(&mut frame.context);
        }
        Ok(())
    });
    let leave = if skip {
        interpreter.continue_loop(levels_of(node))?
    } else {
        interpreter.break_loop(levels_of(node))?
    };
    Ok(Statement::sequence(vec![start, leave]))
}

/// `LeaveNode::compile()`.
fn compile_leave(compiler: &mut Compiler<'_>, node: &Node) -> Result<(), Error> {
    compiler.add_debug_info(node);
    let levels = levels_of(node);
    if node.attr_true("skip") {
        compiler.write_line("rt::loop_next(&mut context);");
        return compiler.continue_loop(levels);
    }
    compiler.break_loop(levels)
}

/// `DefaultsTokenParser`: `{% defaults a = expr, b %}`.
pub struct DefaultsTokenParser;

impl TokenParser for DefaultsTokenParser {
    fn parse(&self, parser: &mut Parser<'_>, token: &Token) -> Result<Node, Error> {
        let mut names = Vec::new();
        let mut values = Vec::new();
        while parser.stream_mut().next_if(TokenType::BlockEnd)?.is_none() {
            let name = parser.stream_mut().expect(TokenType::Name)?.value_bytes();
            if parser
                .stream_mut()
                .next_if_value(TokenType::Operator, b"=")?
                .is_some()
            {
                values.push((name.clone(), parser.parse_expression(0)?));
            }
            names.push(name);
            if parser
                .stream_mut()
                .next_if_value(TokenType::Punctuation, b",")?
                .is_none()
            {
                parser.stream_mut().expect(TokenType::BlockEnd)?;
                break;
            }
        }
        let node = extension_node(
            EXTENSION,
            "DefaultsNode",
            Vec::new(),
            vec![(
                "names",
                Attr::Array(
                    names
                        .into_iter()
                        .enumerate()
                        .map(|(i, n)| (i.into(), Attr::Str(n)))
                        .collect(),
                ),
            )],
            line(token),
        );
        for (name, value) in values {
            node.set_node(Key::Str(name), value)?;
        }
        Ok(node)
    }

    fn tag(&self) -> &'static str {
        "defaults"
    }
}

/// `DefaultsNode::compile()`: each variable the context does not have.
fn compile_defaults(compiler: &mut Compiler<'_>, node: &Node) -> Result<(), Error> {
    compiler.add_debug_info(node);
    let Some(Attr::Array(names)) = node.attr("names") else {
        return Err(Error::logic("A DefaultsNode has names."));
    };
    for (_, name) in names {
        let name = name.as_bytes().unwrap_or_default().to_vec();
        let literal = byte_lit(&name);
        compiler.write_line(&format!("if !rt::has(&context, {literal}) {{"));
        compiler.indent();
        let key = Key::Str(name.clone());
        if let Some(value) = node.node(key) {
            let value = compiler.expr(&value)?;
            compiler.write_line(&format!("let __default = {value};"));
            compiler.write_line(&format!("rt::set(&mut context, {literal}, __default);"));
        } else {
            let message = format!(
                "Default \"{}\" has no value.",
                String::from_utf8_lossy(&name)
            );
            compiler.write_line(&format!(
                "return Err(rt::runtime_error({}.to_vec(), {}, this));",
                byte_lit(message.as_bytes()),
                node.line()
            ));
        }
        compiler.outdent();
        compiler.write_line("}");
    }
    Ok(())
}

/// [`compile_defaults`] for a template that is read at run time.
fn interpret_defaults(interpreter: &mut Interpreter<'_>, node: &Node) -> Result<Statement, Error> {
    let line = interpreter.debug_info(node);
    let Some(Attr::Array(names)) = node.attr("names") else {
        return Err(Error::logic("A DefaultsNode has names."));
    };
    let mut defaults: Vec<(Vec<u8>, Option<Expression>)> = Vec::new();
    for (_, name) in names {
        let name = name.as_bytes().unwrap_or_default().to_vec();
        let value = match node.node(Key::Str(name.clone())) {
            Some(value) => Some(interpreter.expression(&value)?),
            None => None,
        };
        defaults.push((name, value));
    }
    Ok(Statement::new(move |frame| {
        frame.set_line(line);
        for (name, value) in &defaults {
            if rt::has(&frame.context, name) {
                continue;
            }
            let Some(value) = value else {
                let name = String::from_utf8_lossy(name);
                let message = format!("Default \"{name}\" has no value.");
                return Err(rt::runtime_error(message.into_bytes(), line, frame.this));
            };
            let value = value.eval(frame)?;
            rt::set(&mut frame.context, name, value);
        }
        Ok(())
    }))
}

/// `FrameTokenParser`: `{% frame 'name' with vars %}...{% endframe %}`,
/// an embedded template that extends `__parent__`.
#[derive(Default)]
pub struct FrameTokenParser {
    /// Frames parsed so far, by template and line.
    counts: RefCell<HashMap<(String, i64), i64>>,
}

impl TokenParser for FrameTokenParser {
    fn parse(&self, parser: &mut Parser<'_>, token: &Token) -> Result<Node, Error> {
        let lineno = token.line();
        let frame = parser.stream_mut().expect(TokenType::String)?.value_bytes();
        let variables = if parser
            .stream_mut()
            .next_if_value(TokenType::Name, b"with")?
            .is_some()
        {
            Some(parser.parse_expression(0)?)
        } else {
            None
        };
        parser.stream_mut().expect(TokenType::BlockEnd)?;
        parser.stream_mut().inject_tokens(vec![
            Token::new(TokenType::BlockStart, "", lineno),
            Token::new(TokenType::Name, "extends", lineno),
            Token::new(TokenType::Name, "__parent__", lineno),
            Token::new(TokenType::BlockEnd, "", lineno),
        ]);
        let module =
            parser.parse_embedded(EndTest::new("frame", |t| t.test_name(b"endframe")), true)?;
        parser.embed_template(module.clone());
        // an index of its own (as ComponentTokenParser's), from the line
        // and how many frames of that line were parsed before
        let key = (
            parser.stream().source_context().name().to_owned(),
            line(token),
        );
        let count = {
            let mut counts = self.counts.borrow_mut();
            let count = counts.entry(key).or_default();
            *count += 1;
            *count
        };
        let index = 1000 * line(token) + count;
        module.set_attr("index", index);
        parser.stream_mut().expect(TokenType::BlockEnd)?;
        let mut nodes = Vec::new();
        if let Some(variables) = variables {
            nodes.push(("variables", variables));
        }
        Ok(extension_output_node(
            EXTENSION,
            "FrameNode",
            nodes,
            vec![
                ("frame", Attr::Str(frame)),
                (
                    "embedded_template",
                    Attr::from(module.template_name().unwrap_or_default().as_str()),
                ),
                ("embedded_index", Attr::Int(index)),
            ],
            line(token),
        ))
    }

    fn tag(&self) -> &'static str {
        "frame"
    }
}

/// `FrameNode::compile()`: the context (merged with the variables), with
/// `__parent__`; the outer blocks as `outer__<name>`; then the embedded
/// template.
fn compile_frame(compiler: &mut Compiler<'_>, node: &Node) -> Result<(), Error> {
    compiler.add_debug_info(node);
    let frame = node.attr_bytes("frame").unwrap_or_default();
    let template = node.attr_bytes("embedded_template").unwrap_or_default();
    let index = node
        .attr("embedded_index")
        .and_then(|a| a.as_int())
        .unwrap_or_default();
    let mut code = String::from("{\n");
    match node.node("variables") {
        Some(variables) => {
            let variables = compiler.expr(&variables)?;
            let _ = writeln!(
                code,
                "    let mut __frame = rt::core::merge_arrays(env, &[rt::Value::Array(context.clone()), {variables}])?;"
            );
        }
        None => code.push_str("    let mut __frame = context.clone();\n"),
    }
    let _ = writeln!(
        code,
        "    rt::set(&mut __frame, b\"__parent__\", rt::s({}));",
        byte_lit(&frame)
    );
    code.push_str("    let mut __blocks = rt::Blocks::new();\n");
    code.push_str("    for (__name, __block) in blocks.iter() {\n");
    code.push_str("        let mut __renamed = b\"outer__\".to_vec();\n");
    code.push_str("        __renamed.extend_from_slice(__name);\n");
    code.push_str("        __blocks.insert(__renamed, __block.clone());\n");
    code.push_str("    }\n");
    let _ = writeln!(
        code,
        "    this.load(env, &rt::s({}), {}, Some({index}))?.display(env, __frame, &__blocks, out)?;",
        byte_lit(&template),
        node.line()
    );
    code.push('}');
    for text in code.lines() {
        compiler.write_line(text);
    }
    Ok(())
}

/// [`compile_frame`] for a template that is read at run time.
fn interpret_frame(interpreter: &mut Interpreter<'_>, node: &Node) -> Result<Statement, Error> {
    let line = interpreter.debug_info(node);
    let parent = rt::s(&node.attr_bytes("frame").unwrap_or_default());
    let template = rt::s(&node.attr_bytes("embedded_template").unwrap_or_default());
    let index = node
        .attr("embedded_index")
        .and_then(|a| a.as_int())
        .unwrap_or_default();
    let variables = match node.node("variables") {
        Some(variables) => Some(interpreter.expression(&variables)?),
        None => None,
    };
    Ok(Statement::new(move |frame| {
        frame.set_line(line);
        let mut context = frame.context.clone();
        if let Some(variables) = &variables {
            let variables = variables.eval(frame)?;
            context = rt::core::merge_arrays(frame.env, &[rt::Value::Array(context), variables])?;
        }
        rt::set(&mut context, b"__parent__", parent.clone());
        let mut blocks = rt::Blocks::new();
        for (name, block) in frame.blocks.iter() {
            blocks.insert([b"outer__", name].concat(), block.clone());
        }
        frame
            .this
            .load(frame.env, &template, line, Some(index))?
            .display(frame.env, context, &blocks, frame.out)
    }))
}

/// `FrameLexer`: rewrites `<frame:name>`, `<frame:name />` and `</frame>`,
/// then `parent::tokenize()`.
pub struct FrameLexer;

impl LexerOverride for FrameLexer {
    fn tokenize(&self, parent: &Lexer, source: Source) -> Result<TokenStream, Error> {
        let code = rewrite_frames(source.code());
        parent.tokenize_base(Source::with_path(
            code,
            source.name(),
            source.path().to_vec(),
        ))
    }
}

/// `preg_replace_callback('{<frame:(\w+)\s*(/)?>}', ...)` then
/// `str_replace('</frame>', '{% endframe %}', ...)`.
fn rewrite_frames(code: &[u8]) -> Vec<u8> {
    const OPEN: &[u8] = b"<frame:";
    let mut out = Vec::with_capacity(code.len());
    let mut at = 0;
    while at < code.len() {
        if code[at..].starts_with(OPEN)
            && let Some((name, end, closed)) = frame_tag(code, at + OPEN.len())
        {
            out.extend_from_slice(b"{% frame '");
            out.extend_from_slice(name);
            out.extend_from_slice(b"' %}");
            if closed {
                out.extend_from_slice(b"{% endframe %}");
            }
            at = end;
        } else {
            out.push(code[at]);
            at += 1;
        }
    }
    replace_all(&out, b"</frame>", b"{% endframe %}")
}

/// The rest of a `<frame:` tag from `start`: `(\w+)\s*(/)?>`; the name,
/// where the match ends, and whether the `/` is there.
fn frame_tag(code: &[u8], start: usize) -> Option<(&[u8], usize, bool)> {
    let word = |b: &u8| b.is_ascii_alphanumeric() || *b == b'_';
    let name_len = code[start..].iter().take_while(|b| word(b)).count();
    if name_len == 0 {
        return None;
    }
    let mut at = start + name_len;
    // PCRE's `\s`: space, \t, \n, \v, \f, \r
    at += code[at..]
        .iter()
        .take_while(|b| matches!(b, b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r'))
        .count();
    let closed = code.get(at) == Some(&b'/');
    if closed {
        at += 1;
    }
    (code.get(at) == Some(&b'>')).then(|| (&code[start..start + name_len], at + 1, closed))
}

/// `str_replace($search, $replace, $subject)`.
fn replace_all(subject: &[u8], search: &[u8], replace: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(subject.len());
    let mut at = 0;
    while at < subject.len() {
        if subject[at..].starts_with(search) {
            out.extend_from_slice(replace);
            at += search.len();
        } else {
            out.push(subject[at]);
            at += 1;
        }
    }
    out
}

/// `$token->getLine()`.
fn line(token: &Token) -> i64 {
    line_of(token)
}
