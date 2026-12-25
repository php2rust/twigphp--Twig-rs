//! Port of Twig\TokenParser\EmbedTokenParser.php: `{% embed 'base.twig' %}...{% endembed %}`.
//!
//! Upstream: twig/twig src/TokenParser/EmbedTokenParser.php

use super::include::parse_arguments;
use super::{TokenParser, line_of};
use crate::error::Error;
use crate::node::{Node, statement};
use crate::parser::{EndTest, Parser};
use crate::token::{Token, TokenType};

/// `EmbedTokenParser`.
#[derive(Debug, Default)]
pub struct EmbedTokenParser;

fn decide_block_end(token: &Token) -> bool {
    token.test_name(b"endembed")
}

impl TokenParser for EmbedTokenParser {
    fn parse(&self, parser: &mut Parser<'_>, token: &Token) -> Result<Node, Error> {
        let line = token.line();
        let parent = parser.parse_expression(0)?;
        let (variables, only, ignore_missing) = parse_arguments(parser)?;
        // inject a fake parent to make the parent() function work
        parser.stream_mut().inject_tokens(vec![
            Token::new(TokenType::BlockStart, "", line),
            Token::new(TokenType::Name, "extends", line),
            Token::new(TokenType::String, "__parent__", line),
            Token::new(TokenType::BlockEnd, "", line),
        ]);
        let module =
            parser.parse_embedded_template(parent, EndTest::new("embed", decide_block_end))?;
        parser.embed_template(module.clone());
        parser.stream_mut().expect(TokenType::BlockEnd)?;
        let name = module.template_name().unwrap_or_default();
        let index = module
            .attr("index")
            .and_then(|a| a.as_int())
            .unwrap_or_default();
        Ok(statement::embed(
            name.as_bytes(),
            index,
            variables,
            only,
            ignore_missing,
            line_of(token),
        ))
    }

    fn tag(&self) -> &'static str {
        "embed"
    }
}
