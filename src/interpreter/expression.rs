//! The expressions of an interpreted template: each node becomes the
//! [`Expression`] that does what its compiled code does
//! ([`crate::compiler`]), with the same functions of [`crate::runtime`].
//!
//! Upstream: none

use std::mem;
use std::rc::Rc;
#[expect(
    clippy::disallowed_types,
    reason = "an arrow function keeps its body after the expression that made it"
)]
use std::sync::Arc;

use php2rs_compatibility_tools::value::object::EnumCase;
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value, ops};

use super::frame::{Expression, Frame, Statement};
use super::{Interpreter, R, Scope};
use crate::call_stack::with_room;
use crate::callable::{CallableType, TwigCallable};
use crate::compiler::{core_function, name_of, unsupported};
use crate::environment::Environment;
use crate::error::Error;
use crate::extension::sandbox_bridge::{INVALID_STRATEGY, output_strategy, output_strategy_name};
use crate::node::expression::constant;
use crate::node::{Attr, Key, Node, NodeClass};
use crate::runtime as rt;
use crate::runtime::Callable;
use crate::template::Blocks;
use crate::util::callable_arguments::{Parameter, extract_arguments, twig_parameters};

/// A test of an `if` or a ternary: an expression as PHP's `bool`.
pub(super) struct Condition {
    expression: Expression,
    /// `TrueTest`: an empty `Markup` is false.
    is_true_test: bool,
}

impl Condition {
    pub(super) fn holds(&self, frame: &mut Frame<'_>) -> R<bool> {
        let value = self.expression.eval(frame)?;
        Ok(if self.is_true_test {
            rt::true_test(&value)
        } else {
            rt::truthy(&value)
        })
    }
}

/// An argument of a call of a filter, function or test.
enum Argument {
    Value(Expression),
    /// `...$value`.
    Spread(Expression),
    /// The default value of the parameter at this position, when the call
    /// has fewer arguments.
    Default(usize, Value),
}

/// An element of an array literal.
enum Element {
    Push(Expression),
    Keyed(ElementKey, Expression),
    Spread(Expression),
}

enum ElementKey {
    Constant(Value),
    Expression(Expression),
}

/// The value of a constant (`repr()` in a compiled template).
fn constant_value(value: &Attr) -> R {
    Ok(match value {
        Attr::Null => Value::Null,
        Attr::Bool(b) => Value::Bool(*b),
        Attr::Int(i) => Value::Int(*i),
        Attr::Float(f) => Value::Float(*f),
        Attr::Str(s) => rt::s(s),
        Attr::Array(items) => {
            let mut array = rt::ArrayBuilder::new();
            for (key, value) in items {
                let key = match key {
                    Key::Int(i) => Value::Int(*i),
                    Key::Str(s) => rt::s(s),
                };
                array = array.key(&key, constant_value(value)?)?;
            }
            array.done()
        }
        Attr::Callable(_) | Attr::Node(_) => {
            return Err(Error::logic("A callable or a node is not a PHP value."));
        }
    })
}

/// A string made by a render, as a value.
fn string(bytes: Vec<u8>) -> Value {
    Value::String(PhpString::from(bytes))
}

type Binary = fn(&Value, &Value) -> Value;
type FallibleBinary = fn(&Value, &Value) -> R;

/// The PHP operators of two operands that cannot fail.
fn binary_operator(class: NodeClass) -> Option<Binary> {
    use NodeClass as C;
    Some(match class {
        C::EqualBinary => rt::eq,
        C::NotEqualBinary => rt::ne,
        C::LessBinary => rt::lt,
        C::GreaterBinary => rt::gt,
        C::LessEqualBinary => rt::le,
        C::GreaterEqualBinary => rt::ge,
        C::SpaceshipBinary => rt::spaceship,
        C::SameAsBinary => rt::same,
        C::NotSameAsBinary => |a, b| Value::Bool(!rt::same(a, b).is_truthy()),
        _ => return None,
    })
}

/// The PHP operators of two operands that throw for some operands.
fn fallible_binary_operator(class: NodeClass) -> Option<FallibleBinary> {
    use NodeClass as C;
    Some(match class {
        C::AddBinary => |a, b| Ok(ops::add(a, b)?),
        C::SubBinary => |a, b| Ok(ops::sub(a, b)?),
        C::MulBinary => |a, b| Ok(ops::mul(a, b)?),
        C::DivBinary => |a, b| Ok(ops::div(a, b)?),
        C::ModBinary => |a, b| Ok(ops::modulo(a, b)?),
        C::PowerBinary => |a, b| Ok(ops::pow(a, b)?),
        C::BitwiseAndBinary => |a, b| Ok(ops::bit_and(a, b)?),
        C::BitwiseOrBinary => |a, b| Ok(ops::bit_or(a, b)?),
        C::BitwiseXorBinary => |a, b| Ok(ops::bit_xor(a, b)?),
        C::ConcatBinary => |a, b| Ok(ops::concat(a, b)?),
        C::FloorDivBinary => rt::floor_div,
        C::RangeBinary => |a, b| rt::core::range_values(a, b, &Value::Int(1)),
        _ => return None,
    })
}

/// The operators of one operand.
fn unary_operator(class: NodeClass) -> Option<fn(&Value) -> R> {
    use NodeClass as C;
    Some(match class {
        C::NegUnary => |v| Ok(ops::neg(v)?),
        C::PosUnary => |v| Ok(ops::pos(v)?),
        C::NotUnary => |v| Ok(Value::Bool(!rt::truthy(v))),
        C::StringCastUnary => rt::string_cast,
        C::NullTest => |v| Ok(Value::Bool(v.is_null())),
        C::TrueTest => |v| Ok(Value::Bool(rt::true_test(v))),
        C::EvenTest => |v| {
            let rest = ops::modulo(v, &Value::Int(2))?;
            Ok(rt::eq(&rest, &Value::Int(0)))
        },
        C::OddTest => |v| {
            let rest = ops::modulo(v, &Value::Int(2))?;
            Ok(rt::ne(&rest, &Value::Int(0)))
        },
        C::SameAsTrueTest => |v| Ok(rt::same(&Value::Bool(true), v)),
        C::SameAsFalseTest => |v| Ok(rt::same(&Value::Bool(false), v)),
        _ => return None,
    })
}

/// `$value ? $left : $right` with the value already known.
fn either(condition: Condition, left: Expression, right: Expression) -> Expression {
    Expression::new(move |frame| {
        if condition.holds(frame)? {
            left.eval(frame)
        } else {
            right.eval(frame)
        }
    })
}

impl Interpreter<'_> {
    /// The expression of a node (`subcompile()` of an expression), for
    /// [`crate::extension::Extension::interpret_node`] and
    /// [`crate::extension::Extension::interpret_statement`].
    ///
    /// The variables of null-safe accesses live as long as the outermost
    /// expression (see [`crate::compiler::Compiler::expr`]).
    pub fn expression(&mut self, node: &Node) -> R<Expression> {
        if self.expression_depth > 0 {
            self.expression_depth += 1;
            let expression = self.expression_of(node);
            self.expression_depth -= 1;
            return expression;
        }
        let saved = mem::take(&mut self.null_safe_slots);
        self.expression_depth = 1;
        let expression = self.expression_of(node);
        self.expression_depth = 0;
        let slots = mem::replace(&mut self.null_safe_slots, saved);
        let expression = expression?;
        if slots.is_empty() {
            return Ok(expression);
        }
        Ok(Expression::new(move |frame| {
            for slot in &slots {
                frame.set_local(*slot, Value::Null);
            }
            expression.eval(frame)
        }))
    }

    /// A child of a node, as an expression.
    fn child(&mut self, node: &Node, name: &str) -> R<Expression> {
        self.expression(&node.get_node(name)?)
    }

    pub(super) fn condition(&mut self, node: &Node) -> R<Condition> {
        let is_true_test = node.is(NodeClass::TrueTest);
        let expression = if is_true_test {
            self.child(node, "node")?
        } else {
            self.expression(node)?
        };
        Ok(Condition {
            expression,
            is_true_test,
        })
    }

    fn expression_of(&mut self, node: &Node) -> R<Expression> {
        with_room(|| self.expression_of_class(node))
    }

    #[expect(
        clippy::too_many_lines,
        reason = "one arm for each node class, as in the compiler"
    )]
    fn expression_of_class(&mut self, node: &Node) -> R<Expression> {
        use NodeClass as C;
        let class = node.class();
        if class == C::PowerBinary
            && let Some(power) = self.power_of_unary(node)?
        {
            return Ok(power);
        }
        if let Some(operator) = binary_operator(class) {
            let left = self.child(node, "left")?;
            let right = self.child(node, "right")?;
            return Ok(Expression::new(move |frame| {
                let left = left.eval(frame)?;
                let right = right.eval(frame)?;
                Ok(operator(&left, &right))
            }));
        }
        if let Some(operator) = fallible_binary_operator(class) {
            let left = self.child(node, "left")?;
            let right = self.child(node, "right")?;
            return Ok(Expression::new(move |frame| {
                let left = left.eval(frame)?;
                let right = right.eval(frame)?;
                operator(&left, &right)
            }));
        }
        if class == C::NotUnary {
            let inner = self.condition(&node.get_node("node")?)?;
            return Ok(Expression::new(move |frame| {
                Ok(Value::Bool(!inner.holds(frame)?))
            }));
        }
        if let Some(operator) = unary_operator(class) {
            let inner = self.child(node, "node")?;
            return Ok(Expression::new(move |frame| operator(&inner.eval(frame)?)));
        }
        Ok(match class {
            C::ConstantExpression => Expression::constant(if node.is_defined_test_enabled() {
                Value::Bool(true)
            } else {
                constant_value(&node.attr("value").unwrap_or(Attr::Null))?
            }),
            C::ArrayExpression => self.array(node)?,
            C::ContextVariable
            | C::NameExpression
            | C::AssignContextVariable
            | C::AssignNameExpression => self.variable(node),
            C::LocalVariable | C::TempNameExpression => {
                let slot = self.local_slot(node);
                Expression::new(move |frame| Ok(frame.local(slot)))
            }
            C::GetAttrExpression => self.get_attribute(node)?,
            C::CheckToStringNode => self.check_to_string(node)?,
            C::ConditionalExpression => self.legacy_conditional(node)?,
            C::ConditionalTernary | C::ElvisBinary | C::NullCoalesceBinary => {
                let test = self.condition(&node.get_node("test")?)?;
                let left = self.child(node, "left")?;
                let right = self.child(node, "right")?;
                either(test, left, right)
            }
            C::NullCoalesceExpression => self.null_coalesce(node)?,
            C::CoalescedValueExpression => self.coalesced_value(node)?,
            C::SetBinary => {
                let left = node.get_node("left")?;
                let right = self.child(node, "right")?;
                if !matches!(left.class(), C::AssignContextVariable | C::ContextVariable) {
                    return Err(unsupported(node, "This assignment"));
                }
                let name = name_of(&left);
                Expression::new(move |frame| {
                    let value = right.eval(frame)?;
                    Ok(rt::assign(&mut frame.context, &name, value))
                })
            }
            C::SequenceDestructuringSetBinary => self.destructure_sequence(node)?,
            C::ObjectDestructuringSetBinary => self.destructure_object(node)?,
            C::AndBinary | C::OrBinary => {
                let left = self.condition(&node.get_node("left")?)?;
                let right = self.condition(&node.get_node("right")?)?;
                let is_and = class == C::AndBinary;
                Expression::new(move |frame| {
                    // `and` needs its right operand when the left one is
                    // true, `or` when it is false
                    let left = left.holds(frame)?;
                    Ok(Value::Bool(if left == is_and {
                        right.holds(frame)?
                    } else {
                        left
                    }))
                })
            }
            C::XorBinary => {
                let left = self.condition(&node.get_node("left")?)?;
                let right = self.condition(&node.get_node("right")?)?;
                Expression::new(move |frame| {
                    let left = left.holds(frame)?;
                    Ok(Value::Bool(left ^ right.holds(frame)?))
                })
            }
            C::StartsWithBinary | C::EndsWithBinary => {
                // `is_string($l = left) && is_string($r = right) && ...`:
                // the right operand runs only for a string left operand
                let operator: Binary = if class == C::StartsWithBinary {
                    rt::starts_with
                } else {
                    rt::ends_with
                };
                let left = self.child(node, "left")?;
                let right = self.child(node, "right")?;
                Expression::new(move |frame| {
                    let left = left.eval(frame)?;
                    if !matches!(left, Value::String(_)) {
                        return Ok(Value::Bool(false));
                    }
                    Ok(operator(&left, &right.eval(frame)?))
                })
            }
            C::InBinary | C::NotInBinary => {
                let left = self.child(node, "left")?;
                let right = self.child(node, "right")?;
                let is_in = class == C::InBinary;
                Expression::new(move |frame| {
                    let left = left.eval(frame)?;
                    let right = right.eval(frame)?;
                    Ok(Value::Bool(
                        rt::core::in_filter(frame.env, &left, &right)? == is_in,
                    ))
                })
            }
            C::MatchesBinary => {
                let right = self.child(node, "right")?;
                let left = self.child(node, "left")?;
                Expression::new(move |frame| {
                    let right = right.eval(frame)?;
                    let left = left.eval(frame)?;
                    rt::core::matches(&right, &left)
                })
            }
            C::HasSomeBinary | C::HasEveryBinary => {
                let left = self.child(node, "left")?;
                let right = self.child(node, "right")?;
                let is_some = class == C::HasSomeBinary;
                Expression::new(move |frame| {
                    let left = left.eval(frame)?;
                    let right = right.eval(frame)?;
                    let source = frame.this.source();
                    Ok(Value::Bool(if is_some {
                        rt::core::array_some(frame.env, source, &left, &right)?
                    } else {
                        rt::core::array_every(frame.env, source, &left, &right)?
                    }))
                })
            }
            C::SpreadUnary => {
                return Err(unsupported(
                    node,
                    "The spread operator outside of a sequence or a call",
                ));
            }
            C::DivisiblebyTest => {
                let inner = self.child(node, "node")?;
                let divisor = self.expression(&node.get_node("arguments")?.get_node(0i64)?)?;
                Expression::new(move |frame| {
                    let inner = inner.eval(frame)?;
                    let rest = ops::modulo(&inner, &divisor.eval(frame)?)?;
                    Ok(rt::eq(&Value::Int(0), &rest))
                })
            }
            C::SameasTest => {
                let inner = self.child(node, "node")?;
                let other = self.expression(&node.get_node("arguments")?.get_node(0i64)?)?;
                Expression::new(move |frame| {
                    let inner = inner.eval(frame)?;
                    Ok(rt::same(&inner, &other.eval(frame)?))
                })
            }
            C::ConstantTest => self.constant_test(node)?,
            C::DefinedTest | C::DefaultFilter | C::RawFilter => self.child(node, "node")?,
            C::FilterExpression
            | C::FunctionExpression
            | C::TestExpression
            | C::NonStringCoercingInputTest
            | C::EscapeFilter => self.call(node)?,
            C::EnumCasesFunction | C::EnumFunction => self.enum_function(node)?,
            C::RenderSandboxedFunction => self.render_sandboxed(node)?,
            C::ArrowFunctionExpression => self.arrow(node)?,
            C::MacroReferenceExpression => self.macro_reference(node)?,
            C::MethodCallExpression => self.method_call(node)?,
            C::BlockReferenceExpression => self.block_reference(node)?,
            C::ParentExpression => {
                let name = name_of(node);
                Expression::new(move |frame| {
                    let context = frame.context.clone();
                    let (this, blocks) = (frame.this, frame.blocks);
                    this.render_parent_block(frame.env, &name, context, blocks)
                        .map(string)
                })
            }
            C::CaptureNode => self.capture(node)?,
            C::EmptyExpression => Expression::constant(Value::Null),
            C::ExtensionExpression => {
                self.expression_debug_info(node);
                let name = node
                    .attr("extension")
                    .and_then(|a| a.to_php_string())
                    .unwrap_or_default();
                let extension = self.env.extension(&String::from_utf8_lossy(&name))?;
                extension.interpret_node(self, node)?
            }
            C::InlinePrint => {
                let inner = self.child(node, "node")?;
                Expression::new(move |frame| {
                    let value = inner.eval(frame)?;
                    rt::echo(frame.out, &value)?;
                    Ok(Value::Null)
                })
            }
            other => return Err(unsupported(node, other.php_class())),
        })
    }

    /// PHP compiles a unary operator without explicit parentheses as
    /// ` -x`, so `(-x ** y)` is `-(x ** y)` in PHP.
    fn power_of_unary(&mut self, node: &Node) -> R<Option<Expression>> {
        let unary = node.get_node("left")?;
        if !unary.class().is_a(NodeClass::AbstractUnary) || unary.has_explicit_parentheses() {
            return Ok(None);
        }
        let operator = match unary.class() {
            NodeClass::NegUnary | NodeClass::PosUnary | NodeClass::NotUnary => {
                unary_operator(unary.class())
            }
            _ => None,
        }
        .ok_or_else(|| unsupported(node, unary.class().php_class()))?;
        let power = Node::new(
            NodeClass::PowerBinary,
            vec![
                ("left".into(), unary.get_node("node")?),
                ("right".into(), node.get_node("right")?),
            ],
            Vec::new(),
            node.line(),
        );
        let power = self.expression(&power)?;
        Ok(Some(Expression::new(move |frame| {
            operator(&power.eval(frame)?)
        })))
    }

    /// `ConditionalExpression::compile()`: PHP's Elvis form (`expr1` runs
    /// once) when `expr1` and `expr2` are the same node.
    fn legacy_conditional(&mut self, node: &Node) -> R<Expression> {
        let expr1 = node.get_node("expr1")?;
        let expr2 = node.get_node("expr2")?;
        let right = self.child(node, "expr3")?;
        if expr1.ptr_eq(&expr2) {
            let test = self.expression(&expr1)?;
            return Ok(Expression::new(move |frame| {
                let value = test.eval(frame)?;
                if rt::truthy(&value) {
                    Ok(value)
                } else {
                    right.eval(frame)
                }
            }));
        }
        let test = self.condition(&expr1)?;
        let left = self.expression(&expr2)?;
        Ok(either(test, left, right))
    }

    /// `NullCoalesceExpression::compile()`: `??` for a context variable,
    /// else the defined-and-not-null conditional.
    fn null_coalesce(&mut self, node: &Node) -> R<Expression> {
        let left = node.get_node("expr2")?;
        if !left.is(NodeClass::ContextVariable) {
            return self.legacy_conditional(node);
        }
        left.set_attr("always_defined", true);
        let left = self.expression(&left)?;
        let right = self.child(node, "expr3")?;
        Ok(Expression::new(move |frame| {
            let value = left.eval(frame)?;
            if value.is_null() {
                right.eval(frame)
            } else {
                Ok(value)
            }
        }))
    }

    /// `CheckToStringNode::compile()`.
    fn check_to_string(&mut self, node: &Node) -> R<Expression> {
        let expr = node.get_node("expr")?;
        let value = self.expression(&expr)?;
        let line = expr.line();
        let is_spread = node.attr_true("spread");
        Ok(Expression::new(move |frame| {
            let value = value.eval(frame)?;
            let source = frame.this.source();
            if is_spread {
                rt::sandbox::ensure_spread_allowed(frame.env, value, line, source)
            } else {
                rt::sandbox::ensure_to_string_allowed(frame.env, value, line, source)
            }
        }))
    }

    fn destructure_sequence(&mut self, node: &Node) -> R<Expression> {
        self.expression_debug_info(node);
        let left = node.get_node("left")?;
        let right = self.child(node, "right")?;
        let names: Vec<Option<Vec<u8>>> = left
            .key_value_pairs()
            .into_iter()
            .map(|(_, value)| (!value.is(NodeClass::EmptyExpression)).then(|| name_of(&value)))
            .collect();
        Ok(Expression::new(move |frame| {
            let value = right.eval(frame)?;
            let names: Vec<Option<&[u8]>> = names.iter().map(Option::as_deref).collect();
            rt::destructure_sequence(frame.env, &mut frame.context, &names, value)
        }))
    }

    fn destructure_object(&mut self, node: &Node) -> R<Expression> {
        self.expression_debug_info(node);
        let left = node.get_node("left")?;
        let right_node = node.get_node("right")?;
        let right = self.expression(&right_node)?;
        let line = right_node.line();
        let has_sandbox = self.env.has_sandbox();
        let mut targets = Vec::new();
        for (key, value) in left.key_value_pairs() {
            let property = constant_value(&key.attr("value").unwrap_or(Attr::Null))?;
            targets.push((property, name_of(&value)));
        }
        Ok(Expression::new(move |frame| {
            let object = right.eval(frame)?;
            let mut values = Vec::with_capacity(targets.len());
            for (property, _) in &targets {
                values.push(rt::core::get_attribute(
                    frame.env,
                    frame.this.source(),
                    &object,
                    property,
                    &PhpArray::new(),
                    "any",
                    false,
                    false,
                    has_sandbox,
                    line,
                )?);
            }
            for ((_, name), value) in targets.iter().zip(&values) {
                rt::set(&mut frame.context, name, value.clone());
            }
            Ok(Value::Array(PhpArray::list(values)))
        }))
    }

    /// `ConstantTest::compile()`.
    fn constant_test(&mut self, node: &Node) -> R<Expression> {
        let inner = self.child(node, "node")?;
        let arguments = node.get_node("arguments")?;
        let name = self.expression(&arguments.get_node(0i64)?)?;
        let object = match arguments.node(1i64) {
            Some(object) => self.expression(&object)?,
            None => Expression::constant(Value::Null),
        };
        Ok(Expression::new(move |frame| {
            let value = inner.eval(frame)?;
            let object = object.eval(frame)?;
            let name = name.eval(frame)?;
            let constant = rt::core::constant_value(frame.env, &name, &object, false)?;
            Ok(rt::same(&value, &constant))
        }))
    }

    fn array(&mut self, node: &Node) -> R<Expression> {
        if node.is_defined_test_enabled() {
            return Ok(Expression::constant(Value::Bool(true)));
        }
        let pairs = node.key_value_pairs();
        for (_, value) in &pairs {
            if value.is(NodeClass::EmptyExpression) {
                return Err(Error::syntax(
                    "Empty array elements are only allowed in destructuring assignments.",
                    value.line(),
                    node.source_context(),
                ));
            }
        }
        let mut elements = Vec::with_capacity(pairs.len());
        let mut is_sequence = true;
        for (i, (key, value)) in pairs.into_iter().enumerate() {
            let constant_key =
                if key.is(NodeClass::TempNameExpression) || key.is(NodeClass::LocalVariable) {
                    Some(key.attr("name").unwrap_or(Attr::Null))
                } else if key.is(NodeClass::ConstantExpression) {
                    Some(key.attr("value").unwrap_or(Attr::Null))
                } else {
                    None
                };
            let index = i64::try_from(i).unwrap_or(i64::MAX);
            if !matches!(constant_key, Some(Attr::Int(k)) if k == index) {
                is_sequence = false;
            }
            if value.is(NodeClass::SpreadUnary) {
                elements.push(Element::Spread(self.child(&value, "node")?));
                continue;
            }
            let value = self.expression(&value)?;
            elements.push(if is_sequence {
                Element::Push(value)
            } else if let Some(key) = constant_key {
                Element::Keyed(ElementKey::Constant(constant_value(&key)?), value)
            } else {
                Element::Keyed(ElementKey::Expression(self.expression(&key)?), value)
            });
        }
        Ok(Expression::new(move |frame| {
            let mut array = rt::ArrayBuilder::new();
            for element in &elements {
                array = match element {
                    Element::Push(value) => array.push(value.eval(frame)?),
                    Element::Keyed(ElementKey::Constant(key), value) => {
                        array.key(key, value.eval(frame)?)?
                    }
                    Element::Keyed(ElementKey::Expression(key), value) => {
                        let key = rt::string_cast(&key.eval(frame)?)?;
                        array.key(&key, value.eval(frame)?)?
                    }
                    Element::Spread(value) => {
                        let value = value.eval(frame)?;
                        array.spread(frame.env, &value)?
                    }
                };
            }
            Ok(array.done())
        }))
    }

    /// `ContextVariable::compile()`.
    fn variable(&mut self, node: &Node) -> Expression {
        self.expression_debug_info(node);
        let name = name_of(node);
        let special = matches!(name.as_slice(), b"_self" | b"_context" | b"_charset");
        if node.is_defined_test_enabled() {
            if special || node.attr_true("always_defined") {
                return Expression::constant(Value::Bool(true));
            }
            return Expression::new(move |frame| Ok(Value::Bool(rt::has(&frame.context, &name))));
        }
        match name.as_slice() {
            b"_self" => return Expression::new(|frame| Ok(rt::s(frame.this.name()))),
            b"_context" => {
                return Expression::new(|frame| Ok(Value::Array(frame.context.clone())));
            }
            b"_charset" => {
                return Expression::new(|frame| Ok(Value::String(frame.env.charset_string())));
            }
            _ => {}
        }
        if node.attr_true("always_defined")
            || node.attr_true("ignore_strict_check")
            || !self.env.is_strict_variables()
        {
            return Expression::new(move |frame| Ok(rt::get(&frame.context, &name)));
        }
        let line = node.line();
        Expression::new(move |frame| rt::get_strict(&frame.context, &name, line, frame.this))
    }

    /// `GetAttrExpression::compile()`.
    fn get_attribute(&mut self, node: &Node) -> R<Expression> {
        let null_safe = node.attr_true("null_safe");
        let inner = node.get_node("node")?;
        if node.attr_true("ignore_strict_check") {
            inner.set_attr("ignore_strict_check", true);
        }
        // the nearest null-safe access of the chain that is not handled yet
        let mut null_safe_node = null_safe.then(|| node.clone());
        if null_safe_node.is_none() {
            let mut current = inner.clone();
            while current.is(NodeClass::GetAttrExpression) {
                if current.attr_true("null_safe") {
                    null_safe_node = Some(current);
                    break;
                }
                current = current.get_node("node")?;
            }
        }
        let mut guard = None;
        if let Some(null_safe_node) = &null_safe_node
            && !null_safe_node.attr_true("is_short_circuited")
        {
            let slot = self.null_safe_slot(null_safe_node);
            guard = Some((slot, self.child(null_safe_node, "node")?));
            null_safe_node.set_attr("is_short_circuited", true);
        }
        let started = self.expression_line;
        let object = if null_safe {
            let slot = self.null_safe_slot(node);
            Expression::new(move |frame| Ok(frame.local(slot)))
        } else {
            self.expression(&inner)?
        };
        let attribute = self.child(node, "attribute")?;
        let arguments = match node.node("arguments") {
            Some(arguments) => Some(self.expression(&arguments)?),
            None => None,
        };
        let kind = node.attr_bytes("type").unwrap_or_else(|| b"any".to_vec());
        let kind = String::from_utf8_lossy(&kind).into_owned();
        let call_line = self.call_line(started);
        let is_defined_test = node.is_defined_test_enabled();
        let ignore_strict_check = node.attr_true("ignore_strict_check");
        let has_sandbox = self.env.has_sandbox();
        let line = inner.line();
        Ok(Expression::new(move |frame| {
            if let Some((slot, target)) = &guard {
                let target = target.eval(frame)?;
                let is_null = target.is_null();
                frame.set_local(*slot, target);
                if is_null {
                    return Ok(Value::Null);
                }
            }
            let object = object.eval(frame)?;
            let attribute = attribute.eval(frame)?;
            let arguments = match &arguments {
                Some(arguments) => rt::args_array(arguments.eval(frame)?),
                None => PhpArray::new(),
            };
            if let Some(line) = call_line {
                frame.set_line(line);
            }
            rt::core::get_attribute(
                frame.env,
                frame.this.source(),
                &object,
                &attribute,
                &arguments,
                &kind,
                is_defined_test,
                ignore_strict_check,
                has_sandbox,
                line,
            )
        }))
    }

    /// `CoalescedValueExpression::compile()`.
    fn coalesced_value(&mut self, node: &Node) -> R<Expression> {
        let variable = node
            .variable()
            .ok_or_else(|| Error::logic("A coalesced value has a variable."))?;
        let Some(value) = node.node("value") else {
            // releases the value, so that it is not kept until the end
            let name = variable
                .attr_bytes("name")
                .ok_or_else(|| Error::logic("A coalesced value is stored before it is read."))?;
            let slot = self.slot(name);
            return Ok(Expression::new(move |frame| Ok(frame.take_local(slot))));
        };
        let name = self.variable_name();
        variable.set_attr("name", Attr::Str(name.clone()));
        let slot = self.slot(name);
        self.null_safe_slots.push(slot);
        let value = self.expression(&value)?;
        Ok(Expression::new(move |frame| {
            let value = value.eval(frame)?;
            frame.set_local(slot, value.clone());
            Ok(value)
        }))
    }

    /// `GetAttrExpression::getVarName()`.
    fn null_safe_slot(&mut self, node: &Node) -> usize {
        let name = node.attr_bytes("var_name").unwrap_or_else(|| {
            let name = self.variable_name();
            node.set_attr("var_name", Attr::Str(name.clone()));
            name
        });
        let slot = self.slot(name);
        if !self.null_safe_slots.contains(&slot) {
            self.null_safe_slots.push(slot);
        }
        slot
    }

    /// The macro namespace that `MacroVariable::compile()` reads.
    fn macro_namespace(
        &mut self,
        node: &Node,
    ) -> impl Fn(&Frame<'_>) -> R<Rc<rt::MacroNamespace>> + Send + Sync + use<> {
        let name = self.macro_variable_name(node);
        let line = node.line();
        move |frame| {
            if name == b"_self" {
                return Ok(frame.this.macro_namespace());
            }
            rt::macro_namespace(&frame.macros, &name, frame.this, line)
        }
    }

    /// `MacroReferenceExpression::compile()`.
    fn macro_reference(&mut self, node: &Node) -> R<Expression> {
        let namespace = self.macro_namespace(&node.get_node("template")?);
        let name = match node.node("name") {
            Some(name) => self.expression(&name)?,
            None => Expression::constant(string(name_of(node))),
        };
        if node.is_defined_test_enabled() {
            return Ok(Expression::new(move |frame| {
                let namespace = namespace(frame)?;
                let name = rt::bytes(&name.eval(frame)?)?;
                Ok(Value::Bool(namespace.has(
                    frame.env,
                    &name,
                    &frame.context,
                )?))
            }));
        }
        let arguments = self.child(node, "arguments")?;
        let line = node.line();
        Ok(Expression::new(move |frame| {
            let namespace = namespace(frame)?;
            let name = rt::bytes(&name.eval(frame)?)?;
            let arguments = rt::args_array(arguments.eval(frame)?);
            namespace.call(
                frame.env,
                &name,
                &arguments,
                &frame.context,
                line,
                frame.this.source(),
            )
        }))
    }

    /// `MethodCallExpression::compile()`.
    fn method_call(&mut self, node: &Node) -> R<Expression> {
        let name = self.macro_variable_name(&node.get_node("node")?);
        let line = node.line();
        let method = node.attr_bytes("method").unwrap_or_default();
        let method = method.trim_prefix(b"macro_").to_vec();
        if node.is_defined_test_enabled() {
            return Ok(Expression::new(move |frame| {
                let namespace = rt::macro_namespace(&frame.macros, &name, frame.this, line)?;
                Ok(Value::Bool(namespace.has(
                    frame.env,
                    &method,
                    &frame.context,
                )?))
            }));
        }
        let arguments = self.child(node, "arguments")?;
        Ok(Expression::new(move |frame| {
            let arguments = rt::args_array(arguments.eval(frame)?);
            let namespace = rt::macro_namespace(&frame.macros, &name, frame.this, line)?;
            namespace.call(
                frame.env,
                &method,
                &arguments,
                &frame.context,
                line,
                frame.this.source(),
            )
        }))
    }

    /// `BlockReferenceExpression::compile()` as a value.
    fn block_reference(&mut self, node: &Node) -> R<Expression> {
        let template = match node.node("template") {
            Some(template) => Some(self.expression(&template)?),
            None => None,
        };
        let name = self.child(node, "name")?;
        let line = node.line();
        let is_defined_test = node.is_defined_test_enabled();
        Ok(Expression::new(move |frame| {
            let other = match &template {
                Some(template) => {
                    let template = template.eval(frame)?;
                    Some(frame.this.load(frame.env, &template, line, None)?)
                }
                None => None,
            };
            let name = rt::bytes(&name.eval(frame)?)?;
            let no_blocks = Blocks::new();
            let (template, blocks) = match &other {
                Some(other) => (other, &no_blocks),
                None => (frame.this, frame.blocks),
            };
            if is_defined_test {
                return Ok(Value::Bool(template.has_block(
                    frame.env,
                    &name,
                    &frame.context,
                    blocks,
                )?));
            }
            template
                .render_block(frame.env, &name, frame.context.clone(), blocks, true)
                .map(string)
        }))
    }

    /// `EnumFunction::compile()` and `EnumCasesFunction::compile()`: a
    /// constant enum name is checked when the template is read.
    fn enum_function(&mut self, node: &Node) -> R<Expression> {
        let cases = node.is(NodeClass::EnumCasesFunction);
        let function = if cases { "enum_cases" } else { "enum" };
        let arguments = node.get_node("arguments")?;
        let first = arguments.node("enum").or_else(|| arguments.node(0i64));
        let Some(first) =
            first.filter(|f| f.is(NodeClass::ConstantExpression) && arguments.count() == 1)
        else {
            return self.call(node);
        };
        let syntax = |message: String| Error::syntax(message, node.line(), node.source_context());
        let Some(Attr::Str(class)) = first.attr("value") else {
            return Err(syntax(format!(
                "The first argument of the \"{function}\" function must be a string."
            )));
        };
        let options = self.env.core_options();
        let name = String::from_utf8_lossy(&class).into_owned();
        let Some(objects) = options.enums.cases(&name) else {
            return Err(syntax(format!(
                "The first argument of the \"{function}\" function must be the name of an enum, \"{name}\" given."
            )));
        };
        if cases {
            return Ok(Expression::new(move |frame| {
                Ok(rt::core::enum_cases_of(frame.env, &class))
            }));
        }
        let Some(case) = objects.first().and_then(|o| o.downcast_ref::<EnumCase>()) else {
            return Err(syntax(format!(
                "The first argument of the \"enum\" function must be a non-empty enum, \"{name}\" given."
            )));
        };
        let constant = format!("{name}::{}", case.name());
        Ok(Expression::new(move |frame| {
            rt::core::enum_constant(frame.env, constant.as_bytes())
        }))
    }

    /// `ArrowFunctionExpression::compile()`: the closure keeps what the
    /// template has in scope when the expression runs (`use ($context,
    /// $macros)`).
    #[expect(
        clippy::disallowed_types,
        reason = "an arrow function keeps its body after the expression that made it"
    )]
    fn arrow(&mut self, node: &Node) -> R<Expression> {
        self.expression_debug_info(node);
        let names: Vec<Vec<u8>> = node
            .get_node("names")?
            .child_nodes()
            .iter()
            .map(name_of)
            .collect();
        // the body is the outermost expression of the closure
        let saved_scope = mem::replace(&mut self.scope, Scope::Arrow);
        let saved_depth = mem::replace(&mut self.expression_depth, 0);
        let saved_slots = mem::take(&mut self.null_safe_slots);
        let body = self.child(node, "expr");
        self.scope = saved_scope;
        self.expression_depth = saved_depth;
        self.null_safe_slots = saved_slots;
        let function = Arc::new((names, body?));
        Ok(Expression::new(move |frame| {
            let function = Arc::clone(&function);
            let this = Rc::clone(frame.this);
            let context = frame.context.clone();
            let blocks = frame.blocks.clone();
            let macros = frame.macros.clone();
            let locals = frame.locals().to_vec();
            Ok(frame.env.register_arrow(Rc::new(
                move |env: &Environment, arguments: &[Value]| -> R {
                    let (names, body) = &*function;
                    let mut context = context.clone();
                    for (i, name) in names.iter().enumerate() {
                        let value = arguments.get(i).cloned().unwrap_or_default();
                        rt::set(&mut context, name, value);
                    }
                    let mut out = Vec::new();
                    let macros = macros.clone();
                    let locals = locals.clone();
                    body.eval(&mut Frame::of_arrow(
                        env, &this, context, &blocks, macros, locals, &mut out,
                    ))
                },
            )))
        }))
    }

    /// `RenderSandboxedFunction::compile()`: the call without its
    /// `output_strategy` argument, which must be a literal strategy.
    fn render_sandboxed(&mut self, node: &Node) -> R<Expression> {
        let arguments = node.get_node("arguments")?;
        let Some(name) = output_strategy_name(&arguments) else {
            return Err(Error::syntax(
                "Value for argument \"output_strategy\" is required for function \"render_sandboxed\".",
                node.line(),
                node.source_context(),
            ));
        };
        let strategy = arguments.get_node(name.clone())?;
        if output_strategy(&strategy).is_none() {
            return Err(Error::syntax(
                INVALID_STRATEGY,
                strategy.line(),
                strategy.source_context(),
            ));
        }
        let runtime_arguments = Node::nodes(
            arguments
                .children()
                .into_iter()
                .filter(|(key, _)| *key != name)
                .collect(),
            arguments.line(),
        );
        node.set_node("arguments", runtime_arguments)?;
        let expression = self.call(node);
        node.set_node("arguments", arguments)?;
        expression
    }

    /// The default values of the parameters that a call leaves out, for
    /// [`TwigCallable::with_defaults`].
    fn missing_defaults(node: &Node, callable: &TwigCallable) -> R<Vec<Argument>> {
        let Some(rust) = callable.rust_callable().filter(|rust| rust.fills_defaults) else {
            return Ok(Vec::new());
        };
        let has_input = node.has_node("node");
        let first = callable.arguments().len() + usize::from(has_input);
        twig_parameters(callable, &rust.parameters, has_input)
            .iter()
            .enumerate()
            .filter_map(|(index, parameter)| Some((first + index, parameter.default.clone()?)))
            .map(|(index, default)| Ok(Argument::Default(index, constant_value(&default)?)))
            .collect()
    }

    /// `CallExpression::compileCallable()` and `compileArguments()`.
    fn call(&mut self, node: &Node) -> R<Expression> {
        let Some(Attr::Callable(callable)) = node.attr("twig_callable") else {
            return Err(Error::logic("A call node has a callable."));
        };
        if node.is(NodeClass::FunctionExpression)
            && callable.name() == b"constant"
            && node.is_defined_test_enabled()
        {
            let arguments = node.get_node("arguments")?;
            arguments.set_node("checkDefined", constant(true, node.line()))?;
        }
        // `EscapeFilter::compileCallable()`: the template's escaper once the
        // escaper node visitor flagged the node, else the filter's callable.
        let (function, parameters) = if node.is(NodeClass::EscapeFilter)
            && matches!(node.attr("template_escaper"), Some(Attr::Bool(true)))
        {
            core_function("Twig\\Runtime\\EscaperRuntime::escape")
                .map(|((_, function), parameters)| (Function::Known(function), parameters))
                .ok_or_else(|| Error::logic("The escaper is known."))?
        } else {
            find_function(&callable)?
        };
        let started = self.expression_line;
        let bound = callable.arguments().iter().map(|argument| rt::s(argument));
        let mut arguments: Vec<Argument> = bound
            .map(|value| Argument::Value(Expression::constant(value)))
            .collect();
        if let Some(input) = node.node("node") {
            arguments.push(Argument::Value(self.expression(&input)?));
        }
        if let Some(given) = node.node("arguments") {
            for argument in extract_arguments(node, &callable, &parameters, &given)? {
                if argument.is(NodeClass::VariadicExpression) {
                    for (_, value) in argument.key_value_pairs() {
                        arguments.push(self.argument(&value)?);
                    }
                } else {
                    arguments.push(self.argument(&argument)?);
                }
            }
        }
        arguments.extend(Self::missing_defaults(node, &callable)?);
        let call_line = self.call_line(started);
        let line = node.line();
        Ok(Expression::new(move |frame| {
            let mut values = Vec::with_capacity(arguments.len());
            for argument in &arguments {
                match argument {
                    Argument::Value(value) => values.push(value.eval(frame)?),
                    Argument::Spread(value) => {
                        let value = value.eval(frame)?;
                        values.extend(rt::spread_values(frame.env, &value)?);
                    }
                    Argument::Default(index, value) => {
                        if values.len() <= *index {
                            values.push(value.clone());
                        }
                    }
                }
            }
            if let Some(line) = call_line {
                frame.set_line(line);
            }
            let call = rt::Call::new(frame.env, frame.this, &frame.context, line);
            function.call(&call, values)
        }))
    }

    /// An argument of a call, with `...$expr` as it is in PHP.
    fn argument(&mut self, node: &Node) -> R<Argument> {
        Ok(if node.is(NodeClass::SpreadUnary) {
            Argument::Spread(self.child(node, "node")?)
        } else {
            Argument::Value(self.expression(node)?)
        })
    }

    /// A `CaptureNode` (or a body captured like one) as an expression: the
    /// output of the body.
    pub fn capture(&mut self, body: &Node) -> R<Expression> {
        let (body, raw) = if body.is(NodeClass::CaptureNode) {
            (body.get_node("body")?, body.attr_true("raw"))
        } else {
            (body.clone(), false)
        };
        let body = self.captured_body(&body)?;
        Ok(Expression::new(move |frame| {
            let output = frame.captured(&body)?;
            Ok(rt::capture(frame.env, output, raw))
        }))
    }

    /// PHP runs a captured body in a closure: its statements cannot leave
    /// a loop around it.
    fn captured_body(&mut self, body: &Node) -> R<Statement> {
        if self.scope == Scope::Arrow {
            return Err(unsupported(body, "A capture in an arrow function"));
        }
        let loops = mem::take(&mut self.loops);
        let statement = self.statement(body);
        self.loops = loops;
        statement
    }
}

/// The function that a call in a template calls.
enum Function {
    Known(Callable),
    /// A function of the environment that renders the template
    /// ([`TwigCallable::by_name`]).
    ByName(CallableType, Vec<u8>),
}

impl Function {
    fn call(&self, call: &rt::Call<'_>, arguments: Vec<Value>) -> R {
        match self {
            Self::Known(function) => function(call, arguments),
            Self::ByName(kind, name) => rt::by_name(*kind, name)(call, arguments),
        }
    }
}

/// The Rust function and PHP parameters of a callable.
fn find_function(callable: &TwigCallable) -> R<(Function, Vec<Parameter>)> {
    if let Some(rust) = callable.rust_callable() {
        if rust.run.is_some() {
            let function = Function::ByName(callable.callable_type(), callable.name().to_vec());
            return Ok((function, rust.parameters.clone()));
        }
        return super::functions::find(&rust.path)
            .map(|function| (Function::Known(function), rust.parameters.clone()))
            .ok_or_else(|| {
                Error::logic(format!(
                    "The {} \"{}\" cannot be used in a template that is read at run time, because its Rust function \"{}\" is not in the functions given to \"twig::interpreter::functions::add()\".",
                    callable.callable_type().as_str(),
                    String::from_utf8_lossy(callable.name()),
                    rust.path
                ))
            });
    }
    if let Some(php) = callable.callable()
        && let Some(((_, function), parameters)) = core_function(php)
    {
        return Ok((Function::Known(function), parameters));
    }
    Err(callable.not_callable())
}
