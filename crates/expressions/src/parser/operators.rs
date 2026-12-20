//! Operators by precedence (E0F-9.2), loosest first: `OR`, `AND`, `NOT`, predicates
//! (comparisons, `IS`, `IN`, `BETWEEN`, `LIKE`, `ILIKE`), `+ - ||` (one level), `* / %`,
//! prefix `+ -`.
//!
//! Predicates do not chain: `a = b = c` cannot be parsed. Binary operators of one level
//! associate to the left. Forms the grammar lacks (`LIKE … ESCAPE`, `BETWEEN SYMMETRIC`,
//! `IS TRUE`, quantified comparisons) cannot be parsed either (`E0F-01`, E0F-9.1).

use menura_model::expression::{BinaryOperator, Expression, LikeCase, UnaryOperator};

use super::{Node, Parsed, Parser};
use crate::lexer::{Symbol, TokenKind};

impl Parser<'_> {
    /// A complete expression.
    ///
    /// Each level reads its first operand, then continues in a step of its own, so that the
    /// frames that stay open while a nested operand is read are small (E0F-2.2).
    pub(super) fn expression(&mut self) -> Parsed<Node> {
        let left = self.conjunction()?;
        self.disjunction_after(left)
    }

    /// The `OR` operands after `left`.
    fn disjunction_after(&mut self, mut left: Node) -> Parsed<Node> {
        while self.eat_keyword("OR") {
            let right = self.part(Self::conjunction)?;
            left = self.binary(BinaryOperator::Or, left, right)?;
        }
        Ok(left)
    }

    fn conjunction(&mut self) -> Parsed<Node> {
        let left = self.negation()?;
        self.conjunction_after(left)
    }

    /// The `AND` operands after `left`.
    fn conjunction_after(&mut self, mut left: Node) -> Parsed<Node> {
        while self.eat_keyword("AND") {
            let right = self.part(Self::negation)?;
            left = self.binary(BinaryOperator::And, left, right)?;
        }
        Ok(left)
    }

    fn negation(&mut self) -> Parsed<Node> {
        if self.eat_keyword("NOT") {
            let operand = self.part(Self::negation)?;
            return self.unary(UnaryOperator::Not, operand);
        }
        self.predicate()
    }

    fn predicate(&mut self) -> Parsed<Node> {
        let left = self.additive()?;
        self.predicate_after(left)
    }

    /// The predicate that follows `left`, if any.
    fn predicate_after(&mut self, left: Node) -> Parsed<Node> {
        if let Some(operator) = self.comparison_operator() {
            self.position += 1;
            self.reject_quantifier()?;
            let right = self.part(Self::additive)?;
            return self.binary(operator, left, right);
        }
        if self.eat_keyword("IS") {
            return self.is_test(left);
        }
        let negated = self.keyword_at(0, "NOT")
            && ["IN", "BETWEEN", "LIKE", "ILIKE"]
                .iter()
                .any(|keyword| self.keyword_at(1, keyword));
        if negated {
            self.position += 1;
        }
        if self.eat_keyword("IN") {
            return self.in_list(left, negated);
        }
        if self.eat_keyword("BETWEEN") {
            return self.between(left, negated);
        }
        let case = if self.eat_keyword("LIKE") {
            LikeCase::Sensitive
        } else if self.eat_keyword("ILIKE") {
            LikeCase::Insensitive
        } else {
            return Ok(left);
        };
        self.like(left, case, negated)
    }

    fn comparison_operator(&self) -> Option<BinaryOperator> {
        let TokenKind::Symbol(symbol) = self.peek_kind_at(0)? else {
            return None;
        };
        Some(match symbol {
            Symbol::Equal => BinaryOperator::Equal,
            Symbol::NotEqual => BinaryOperator::NotEqual,
            Symbol::Less => BinaryOperator::Less,
            Symbol::LessOrEqual => BinaryOperator::LessOrEqual,
            Symbol::Greater => BinaryOperator::Greater,
            Symbol::GreaterOrEqual => BinaryOperator::GreaterOrEqual,
            _ => return None,
        })
    }

    /// `= ANY (…)`, `= SOME (…)` and `= ALL (…)` are not in the grammar (E0F-9.1).
    fn reject_quantifier(&self) -> Parsed<()> {
        let quantified = ["ANY", "SOME", "ALL"]
            .iter()
            .any(|keyword| self.keyword_at(0, keyword))
            && self.symbol_at(1, Symbol::LeftParenthesis);
        if quantified {
            return Err(self.unexpected("an operand"));
        }
        Ok(())
    }

    /// After `IS`: `[NOT] NULL` or `[NOT] DISTINCT FROM operand`.
    fn is_test(&mut self, left: Node) -> Parsed<Node> {
        let negated = self.eat_keyword("NOT");
        if self.eat_keyword("NULL") {
            let depth = self.depth_over(left.depth)?;
            return Ok(Node {
                expression: Box::new(Expression::IsNull {
                    operand: left.expression,
                    negated,
                }),
                depth,
            });
        }
        if self.eat_keyword("DISTINCT") {
            self.expect_keyword("FROM")?;
            let right = self.part(Self::additive)?;
            let depth = self.depth_over(left.depth.max(right.depth))?;
            return Ok(Node {
                expression: Box::new(Expression::IsDistinctFrom {
                    left: left.expression,
                    right: right.expression,
                    negated,
                }),
                depth,
            });
        }
        Err(self.unexpected("NULL or DISTINCT FROM"))
    }

    fn in_list(&mut self, operand: Node, negated: bool) -> Parsed<Node> {
        self.expect_symbol(Symbol::LeftParenthesis)?;
        let (list, list_depth) = self.list_of(Self::additive)?;
        self.expect_symbol(Symbol::RightParenthesis)?;
        let depth = self.depth_over(operand.depth.max(list_depth))?;
        Ok(Node {
            expression: Box::new(Expression::InList {
                operand: operand.expression,
                list,
                negated,
            }),
            depth,
        })
    }

    /// One or more expressions separated by commas, each a part of the construct that holds
    /// the list, and the depth of the deepest.
    pub(super) fn expression_list(&mut self) -> Parsed<(Vec<Expression>, usize)> {
        self.list_of(Self::expression)
    }

    /// One or more operands read by `level`, separated by commas, each a part of the construct
    /// that holds the list, and the depth of the deepest. The list of `IN` holds value
    /// expressions only, as the grammar's `inListExpr` states (E0F-9.1).
    fn list_of(
        &mut self,
        level: fn(&mut Self) -> Parsed<Node>,
    ) -> Parsed<(Vec<Expression>, usize)> {
        let mut list = Vec::new();
        let mut depth = 0;
        loop {
            let node = self.part(level)?;
            depth = depth.max(node.depth);
            list.push(*node.expression);
            if !self.eat_symbol(Symbol::Comma) {
                return Ok((list, depth));
            }
        }
    }

    fn between(&mut self, operand: Node, negated: bool) -> Parsed<Node> {
        let low = self.part(Self::additive)?;
        self.expect_keyword("AND")?;
        let high = self.part(Self::additive)?;
        let depth = self.depth_over(operand.depth.max(low.depth).max(high.depth))?;
        Ok(Node {
            expression: Box::new(Expression::Between {
                operand: operand.expression,
                low: low.expression,
                high: high.expression,
                negated,
            }),
            depth,
        })
    }

    fn like(&mut self, operand: Node, case: LikeCase, negated: bool) -> Parsed<Node> {
        let pattern = self.part(Self::additive)?;
        let depth = self.depth_over(operand.depth.max(pattern.depth))?;
        Ok(Node {
            expression: Box::new(Expression::Like {
                operand: operand.expression,
                pattern: pattern.expression,
                case,
                negated,
            }),
            depth,
        })
    }

    pub(super) fn additive(&mut self) -> Parsed<Node> {
        let left = self.multiplicative()?;
        self.additive_after(left)
    }

    /// The `+`, `-` and `||` operands after `left`.
    fn additive_after(&mut self, mut left: Node) -> Parsed<Node> {
        loop {
            let operator = if self.eat_symbol(Symbol::Plus) {
                BinaryOperator::Add
            } else if self.eat_symbol(Symbol::Minus) {
                BinaryOperator::Subtract
            } else if self.eat_symbol(Symbol::Concatenate) {
                BinaryOperator::Concatenate
            } else {
                return Ok(left);
            };
            let right = self.part(Self::multiplicative)?;
            left = self.binary(operator, left, right)?;
        }
    }

    fn multiplicative(&mut self) -> Parsed<Node> {
        let left = self.prefixed()?;
        self.multiplicative_after(left)
    }

    /// The `*`, `/` and `%` operands after `left`.
    fn multiplicative_after(&mut self, mut left: Node) -> Parsed<Node> {
        loop {
            let operator = if self.eat_symbol(Symbol::Star) {
                BinaryOperator::Multiply
            } else if self.eat_symbol(Symbol::Slash) {
                BinaryOperator::Divide
            } else if self.eat_symbol(Symbol::Percent) {
                BinaryOperator::Modulo
            } else {
                return Ok(left);
            };
            let right = self.part(Self::prefixed)?;
            left = self.binary(operator, left, right)?;
        }
    }

    fn prefixed(&mut self) -> Parsed<Node> {
        let operator = if self.eat_symbol(Symbol::Plus) {
            UnaryOperator::Plus
        } else if self.eat_symbol(Symbol::Minus) {
            UnaryOperator::Minus
        } else {
            return self.primary();
        };
        let operand = self.part(Self::prefixed)?;
        self.unary(operator, operand)
    }

    /// `left operator right`, one level deeper than its deeper operand.
    fn binary(&self, operator: BinaryOperator, left: Node, right: Node) -> Parsed<Node> {
        let depth = self.depth_over(left.depth.max(right.depth))?;
        Ok(Node {
            expression: Box::new(Expression::Binary {
                operator,
                left: left.expression,
                right: right.expression,
            }),
            depth,
        })
    }

    /// `operator operand`, one level deeper than its operand.
    fn unary(&self, operator: UnaryOperator, operand: Node) -> Parsed<Node> {
        let depth = self.depth_over(operand.depth)?;
        Ok(Node {
            expression: Box::new(Expression::Unary {
                operator,
                operand: operand.expression,
            }),
            depth,
        })
    }
}
