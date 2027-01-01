//! An [`Error`] as the exception that PHP code throws and catches, and an
//! exception that PHP code threw as an [`Error`].
//!
//! The exception keeps its object on its way through a template. So the
//! code that catches it gets its class, its own methods and the exceptions
//! before it, as in PHP.
//!
//! Upstream: twig/twig src/Error/Error.php src/Source.php

#![expect(
    clippy::disallowed_types,
    reason = "the template Source is shared by its errors, like the PHP object"
)]

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Object, PhpArray, PhpObject, PhpString, Thrown, Value};

use crate::error::{Error, ErrorKind};
use crate::source::Source;

/// The classes of Twig's errors, each one before its parent.
const TWIG_ERRORS: [ErrorKind; 11] = [
    ErrorKind::SecurityNotAllowedTag,
    ErrorKind::SecurityNotAllowedFilter,
    ErrorKind::SecurityNotAllowedFunction,
    ErrorKind::SecurityNotAllowedTest,
    ErrorKind::SecurityNotAllowedMethod,
    ErrorKind::SecurityNotAllowedProperty,
    ErrorKind::Security,
    ErrorKind::Syntax,
    ErrorKind::Loader,
    ErrorKind::Runtime,
    ErrorKind::Error,
];

/// An error of Twig, or of a class that an application made below one.
#[derive(Debug)]
struct ErrorObject(Error);

impl ErrorObject {
    /// The object of the application's own class.
    fn own(&self) -> Option<&Object> {
        self.0.thrown()?.object.as_ref()
    }
}

impl PhpObject for ErrorObject {
    fn class(&self) -> &str {
        self.0.class()
    }

    fn properties(&self) -> PhpArray {
        self.own()
            .map_or_else(PhpArray::new, |object| object.properties())
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        let kind = self.0.kind();
        let mut names = vec![self.class(), kind.class(), ErrorKind::Error.class()];
        names.extend(["Exception", "Throwable", "Stringable"]);
        if kind.is_security_error() {
            names.push(ErrorKind::Security.class());
        }
        names.iter().any(|name| name.eq_ignore_ascii_case(class))
            || self.own().is_some_and(|object| object.instance_of(class))
    }

    fn methods(&self) -> Vec<String> {
        let methods = [
            "getMessage",
            "getCode",
            "getPrevious",
            "getRawMessage",
            "getTemplateLine",
            "getTemplateColumn",
            "getSourceContext",
        ];
        let mut methods = methods.map(str::to_owned).to_vec();
        for method in self.own().into_iter().flat_map(|object| object.methods()) {
            if !methods
                .iter()
                .any(|known| known.eq_ignore_ascii_case(&method))
            {
                methods.push(method);
            }
        }
        methods
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let error = &self.0;
        let text = |bytes: &[u8]| Value::String(PhpString::from(bytes));
        Some(Ok(match name.to_ascii_lowercase().as_str() {
            "getmessage" => text(error.message()),
            "getcode" => error.thrown().map_or(Value::Int(0), Thrown::get_code),
            "getprevious" => error.previous().map_or(Value::Null, |previous| {
                Value::Object(exception_object(previous.to_thrown()))
            }),
            "getrawmessage" => text(error.raw_message()),
            "gettemplateline" => Value::Int(error.template_line()),
            "gettemplatecolumn" => error
                .template_column()
                .and_then(|column| i64::try_from(column).ok())
                .map_or(Value::Null, Value::Int),
            "getsourcecontext" => error.source_context().map_or(Value::Null, |source| {
                Value::new_object(SourceObject(Arc::clone(source)))
            }),
            // The file is that of the template when it has one.
            "getfile" if error.file().is_some() => text(error.file()?),
            "getline" if error.line().is_some() => Value::Int(error.line()?),
            _ => return self.own()?.call_method(name, arguments),
        }))
    }
}

/// The object of an exception; one without an object gets one that says the
/// same.
fn exception_object(thrown: Thrown) -> Object {
    match thrown.object {
        Some(object) => object,
        None => Arc::new(PlainException(thrown)),
    }
}

/// An exception of which only the class, the message, the code and the
/// previous exception are known.
#[derive(Debug)]
struct PlainException(Thrown);

impl PhpObject for PlainException {
    fn class(&self) -> &str {
        &self.0.class
    }

    fn properties(&self) -> PhpArray {
        self.0.properties.clone()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        ["Throwable", "Stringable", self.class()]
            .iter()
            .any(|name| name.eq_ignore_ascii_case(class))
    }

    fn methods(&self) -> Vec<String> {
        ["getMessage", "getCode", "getPrevious"]
            .map(str::to_owned)
            .to_vec()
    }

    fn call_method(&self, name: &str, _: &[Value]) -> Option<Result<Value, Thrown>> {
        Some(Ok(match name.to_ascii_lowercase().as_str() {
            "getmessage" => Value::String(self.0.message.clone()),
            "getcode" => self.0.get_code(),
            "getprevious" => self.0.previous.as_ref().map_or(Value::Null, |previous| {
                Value::Object(exception_object(Thrown::clone(previous)))
            }),
            _ => return None,
        }))
    }
}

/// `Twig\Source`.
#[derive(Debug)]
struct SourceObject(Arc<Source>);

impl PhpObject for SourceObject {
    fn class(&self) -> &'static str {
        "Twig\\Source"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        ["getCode", "getName", "getPath"]
            .map(str::to_owned)
            .to_vec()
    }

    fn call_method(&self, name: &str, _: &[Value]) -> Option<Result<Value, Thrown>> {
        let text = match name.to_ascii_lowercase().as_str() {
            "getcode" => self.0.code(),
            "getname" => self.0.name().as_bytes(),
            "getpath" => self.0.path(),
            _ => return None,
        };
        Some(Ok(Value::String(PhpString::from(text))))
    }
}

impl Error {
    /// What `throw` of this error gives to PHP code: its class and its
    /// message, with an object. An exception that PHP code threw stays the
    /// same object.
    #[must_use]
    pub fn to_thrown(&self) -> Thrown {
        let is_twig_error = self.kind().is_twig_error();
        if let Some(thrown) = self.thrown()
            && !is_twig_error
        {
            return thrown.clone();
        }
        let mut thrown = Thrown::new(self.class(), PhpString::from(self.message()), 0);
        thrown.previous = self
            .previous()
            .map(|previous| Box::new(previous.to_thrown()));
        if is_twig_error {
            return thrown.with_object(Arc::new(ErrorObject(self.clone())));
        }
        thrown
    }
}

/// The class of Twig that `thrown` is, if it is an error of Twig.
fn twig_kind(thrown: &Thrown) -> Option<ErrorKind> {
    let is_a = |kind: &ErrorKind| {
        thrown.class.eq_ignore_ascii_case(kind.class())
            || thrown
                .object
                .as_ref()
                .is_some_and(|object| object.instance_of(kind.class()))
    };
    TWIG_ERRORS.into_iter().find(is_a)
}

/// What PHP code called from a template threw. An error of Twig, such as
/// that of a template which the code rendered, stays one; a template gives
/// another exception as the previous one of a `RuntimeError`
/// ([`Error::guess_line`]).
impl From<Thrown> for Error {
    fn from(thrown: Thrown) -> Self {
        let known = thrown.object.as_ref();
        if let Some(object) = known.and_then(|object| object.downcast_ref::<ErrorObject>()) {
            return object.0.clone();
        }
        let message = thrown.message.as_bytes().to_vec();
        let mut error = match twig_kind(&thrown) {
            Some(kind) => {
                let ask = |method: &str| {
                    let answer = thrown.object.as_ref()?.call_method(method, &[])?;
                    answer.ok().filter(|answer| !matches!(answer, Value::Null))
                };
                let raw = ask("getRawMessage").and_then(|message| message.to_php_string());
                let line = match ask("getTemplateLine") {
                    Some(Value::Int(line)) => line,
                    _ => -1,
                };
                let source = ask("getSourceContext").and_then(|source| {
                    let source = source.as_object()?.downcast_ref::<SourceObject>()?;
                    Some(Arc::clone(&source.0))
                });
                let message = raw.map_or(message, |raw| raw.as_bytes().to_vec());
                Self::new(kind, message, line, source)
            }
            None => Self::exception(thrown.class.as_str(), message),
        };
        if let Some(previous) = &thrown.previous {
            error = error.with_previous(Self::from(Thrown::clone(previous)));
        }
        error.with_thrown(thrown)
    }
}
