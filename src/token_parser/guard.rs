//! Port of Twig\TokenParser\GuardTokenParser.php: `{% guard function name %}...{% else %}...{% endguard %}`.
//!
//! Upstream: twig/twig src/TokenParser/GuardTokenParser.php

use super::TokenParser;
use crate::error::{Error, ErrorKind};
use crate::node::Node;
use crate::parser::{EndTest, Parser};
use crate::token::{Token, TokenType};
use crate::token_stream::to_line;

/// `GuardTokenParser`.
#[derive(Debug, Default)]
pub struct GuardTokenParser;

fn decide_guard_fork(token: &Token) -> bool {
    token.test_names(&[b"else", b"endguard"])
}

fn decide_guard_end(token: &Token) -> bool {
    token.test_names(&[b"endguard"])
}

impl TokenParser for GuardTokenParser {
    fn parse(&self, parser: &mut Parser<'_>, token: &Token) -> Result<Node, Error> {
        let type_token = parser.stream_mut().expect(TokenType::Name)?;
        let kind = type_token.value_bytes();
        if !matches!(kind.as_slice(), b"function" | b"filter" | b"test") {
            let mut message = b"Supported guard types are function, filter and test, \"".to_vec();
            message.extend_from_slice(&kind);
            message.extend_from_slice(b"\" given.");
            return Err(Error::syntax(
                message,
                to_line(type_token.line()),
                Some(parser.stream().source_context().clone()),
            ));
        }
        let mut name = parser.stream_mut().expect(TokenType::Name)?.value_bytes();
        if kind == b"test" && parser.stream().test(TokenType::Name) {
            name.push(b' ');
            name.extend_from_slice(&parser.current_token().value_bytes());
            parser.stream_mut().next()?;
        }
        let env = parser.environment();
        let found = match kind.as_slice() {
            b"function" => env.function(&name),
            b"filter" => env.filter(&name),
            _ => env.test(&name),
        };
        let exists = match found {
            Ok(callable) => callable.is_some(),
            // an undefined-callable callback's SyntaxError means it does not exist
            Err(error) if error.kind() == ErrorKind::Syntax => false,
            Err(error) => return Err(error),
        };
        parser.stream_mut().expect(TokenType::BlockEnd)?;
        let fork = EndTest::new("guard", decide_guard_fork);
        let body = if exists {
            parser.subparse(Some(fork), false)?
        } else {
            parser.subparse_ignore_unknown_twig_callables(Some(fork), false)?;
            Node::empty(0)
        };
        let else_node = if parser.stream_mut().next()?.value_bytes() == b"else" {
            parser.stream_mut().expect(TokenType::BlockEnd)?;
            let end = EndTest::new("guard", decide_guard_end);
            if exists {
                parser.subparse_ignore_unknown_twig_callables(Some(end), true)?;
                Node::empty(0)
            } else {
                parser.subparse(Some(end), true)?
            }
        } else {
            Node::empty(0)
        };
        parser.stream_mut().expect(TokenType::BlockEnd)?;
        Ok(Node::list(
            vec![if exists { body } else { else_node }],
            to_line(token.line()),
        ))
    }

    fn tag(&self) -> &'static str {
        "guard"
    }
}
