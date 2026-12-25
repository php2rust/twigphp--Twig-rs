//! TokenStreamTest.php at twig/twig 8e37d923b298a6a82023b741ec49db46bf443689.
//! Names and assertions are PHPUnit's. `setUp()` is [`tokens`].
//!
//! Upstream: twig/twig tests/TokenStreamTest.php

#[expect(
    clippy::disallowed_types,
    reason = "the stream shares its template Source, like the PHP object"
)]
use std::sync::Arc;

use twig::Source;
use twig::error::{Error, ErrorKind};
use twig::token::{Token, TokenType};
use twig::token_stream::TokenStream;

/// `setUp()`: seven text tokens and the end of the template.
fn tokens() -> Vec<Token> {
    let mut tokens: Vec<Token> = (1..=7)
        .map(|i| Token::new(TokenType::Text, i.to_string(), 1))
        .collect();
    tokens.push(Token::new(TokenType::Eof, "0", 1));
    tokens
}

/// `new TokenStream($tokens, new Source('', ''))`.
#[expect(
    clippy::disallowed_types,
    reason = "the stream shares its template Source, like the PHP object"
)]
fn stream(tokens: Vec<Token>) -> TokenStream {
    TokenStream::new(tokens, Arc::new(Source::new("", "")))
}

#[test]
fn testNext() {
    let mut stream = stream(tokens());
    let mut repr = Vec::new();
    while !stream.is_eof() {
        let token = stream.next().unwrap();

        repr.push(String::from_utf8(token.value_bytes()).unwrap());
    }
    assert_eq!(
        "1, 2, 3, 4, 5, 6, 7",
        repr.join(", "),
        "->next() advances the pointer and returns the current token"
    );
}

/// `expectException(SyntaxError::class)` and its message.
fn assert_end_of_template(result: Result<(), Error>) {
    let error = result.unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Syntax);
    let message = String::from_utf8_lossy(error.message());
    assert!(message.contains("Unexpected end of template"), "{message}");
}

#[test]
fn testEndOfTemplateNext() {
    let mut stream = stream(vec![Token::new(TokenType::BlockStart, "1", 1)]);

    assert_end_of_template((|| {
        while !stream.is_eof() {
            stream.next()?;
        }
        Ok(())
    })());
}

#[test]
fn testEndOfTemplateLook() {
    let mut stream = stream(vec![Token::new(TokenType::BlockStart, "1", 1)]);

    assert_end_of_template((|| {
        while !stream.is_eof() {
            stream.look(1)?;
            stream.next()?;
        }
        Ok(())
    })());
}
