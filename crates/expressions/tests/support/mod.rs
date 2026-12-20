//! Builders that keep expected trees short in the tests.

#![allow(
    dead_code,
    reason = "each test file uses a different part of the builders"
)]

pub(crate) mod generator;

use menura_expressions::{ExpressionCode, parse};
use menura_model::expression::{
    BinaryOperator, DecimalLiteral, Expression, Identifier, IntegerLiteral, Literal, Reference,
    ScalarFunction,
};

pub(crate) fn column(name: &str) -> Expression {
    Expression::Reference(Reference {
        qualifier: None,
        name: Identifier::regular(name).expect("regular identifier"),
    })
}

pub(crate) fn field(dataset: &str, name: &str) -> Expression {
    Expression::Reference(Reference {
        qualifier: Some(Identifier::regular(dataset).expect("regular identifier")),
        name: Identifier::regular(name).expect("regular identifier"),
    })
}

pub(crate) fn integer(digits: &str) -> Expression {
    Expression::Literal(Literal::Integer(
        IntegerLiteral::new(digits).expect("digits"),
    ))
}

pub(crate) fn decimal(integer_digits: &str, fraction_digits: &str) -> Expression {
    Expression::Literal(Literal::Decimal(
        DecimalLiteral::new(integer_digits, fraction_digits).expect("digits"),
    ))
}

pub(crate) fn text(value: &str) -> Expression {
    Expression::Literal(Literal::Text(value.to_owned()))
}

pub(crate) fn binary(operator: BinaryOperator, left: Expression, right: Expression) -> Expression {
    Expression::Binary {
        operator,
        left: Box::new(left),
        right: Box::new(right),
    }
}

pub(crate) fn call(function: ScalarFunction, arguments: Vec<Expression>) -> Expression {
    Expression::Function {
        function,
        arguments,
    }
}

/// Parses `text`, panicking with the error when it fails.
pub(crate) fn tree(text: &str) -> Expression {
    match parse(text) {
        Ok(tree) => tree,
        Err(error) => panic!("{text:?} should parse: {error}"),
    }
}

/// The code of the error `text` gives, panicking when it parses.
pub(crate) fn code_of(text: &str) -> ExpressionCode {
    match parse(text) {
        Ok(tree) => panic!("{text:?} should fail, parsed as {tree:?}"),
        Err(error) => error.code(),
    }
}

/// Asserts that every text parses.
pub(crate) fn assert_parses(texts: &[&str]) {
    for text in texts {
        tree(text);
    }
}

/// Asserts that every text fails with `code`.
pub(crate) fn assert_code(code: ExpressionCode, texts: &[&str]) {
    for text in texts {
        assert_eq!(code_of(text), code, "{text:?}");
    }
}
