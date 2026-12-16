//! The loops of a script that never end: a `while`, `do … while` or `for` whose condition is always true (none, a
//! true literal, a number other than 0 and NaN with or without a sign, a string that is not empty, an array or object literal, or a `!` of
//! a value always false) and that nothing in its body leaves. A way out is a `return`, a `throw`, a `break` that ends
//! this loop or one around it, a `continue` of a loop around it, or a `yield` or `await`, which gives the page back
//! while the loop waits. A way out in a function, arrow or class written inside the loop is not one: it leaves that
//! function, not the loop. The check is a lint for what an author writes by accident, not a proof that a page ends.
use oxc_ast::ast::{
    ArrowFunctionExpression, AwaitExpression, BreakStatement, Class, ContinueStatement,
    DoWhileStatement, Expression, ForInStatement, ForOfStatement, ForStatement, Function,
    LabeledStatement, ReturnStatement, Statement, SwitchStatement, ThrowStatement, UnaryOperator,
    WhileStatement, YieldExpression,
};
use oxc_ast_visit::{walk, Visit};
use oxc_syntax::scope::ScopeFlags;

/// The bytes, in the script, where each loop that never ends starts, in the order they appear.
pub fn endless_loops(program: &oxc_ast::ast::Program<'_>) -> Vec<u32> {
    let mut finder = Finder::default();
    finder.visit_program(program);
    finder.found
}

#[derive(Default)]
struct Finder<'a> {
    found: Vec<u32>,
    /// The labels written right before the statement being visited, when it is a loop's.
    labels: Vec<&'a str>,
}

impl<'a> Finder<'a> {
    fn judge(
        &mut self,
        start: u32,
        always: bool,
        body: &Statement<'a>,
        heads: [Option<&Expression<'a>>; 2],
    ) {
        let own = std::mem::take(&mut self.labels);
        if always && !Exits::any(body, heads, &own) {
            self.found.push(start);
        }
    }
}

impl<'a> Visit<'a> for Finder<'a> {
    fn visit_labeled_statement(&mut self, it: &LabeledStatement<'a>) {
        if matches!(
            it.body,
            Statement::LabeledStatement(_)
                | Statement::WhileStatement(_)
                | Statement::DoWhileStatement(_)
                | Statement::ForStatement(_)
        ) {
            self.labels.push(it.label.name.as_str());
        } else {
            self.labels.clear();
        }
        walk::walk_labeled_statement(self, it);
    }

    fn visit_while_statement(&mut self, it: &WhileStatement<'a>) {
        let heads = [Some(&it.test), None];
        self.judge(it.span.start, is_always_true(&it.test), &it.body, heads);
        walk::walk_while_statement(self, it);
    }

    fn visit_do_while_statement(&mut self, it: &DoWhileStatement<'a>) {
        let heads = [Some(&it.test), None];
        self.judge(it.span.start, is_always_true(&it.test), &it.body, heads);
        walk::walk_do_while_statement(self, it);
    }

    fn visit_for_statement(&mut self, it: &ForStatement<'a>) {
        let always = it.test.as_ref().is_none_or(is_always_true);
        let heads = [it.test.as_ref(), it.update.as_ref()];
        self.judge(it.span.start, always, &it.body, heads);
        walk::walk_for_statement(self, it);
    }
}

/// Whether `test` is true each time it is read, whatever the page holds.
fn is_always_true(test: &Expression<'_>) -> bool {
    let mut test = test;
    let mut negated = false;
    loop {
        match test {
            Expression::ParenthesizedExpression(inner) => test = &inner.expression,
            Expression::UnaryExpression(unary) if unary.operator == UnaryOperator::LogicalNot => {
                negated = !negated;
                test = &unary.argument;
            }
            _ => break,
        }
    }
    let truth = match test {
        Expression::BooleanLiteral(literal) => Some(literal.value),
        Expression::NumericLiteral(literal) => Some(is_truthy_number(literal.value)),
        Expression::UnaryExpression(unary)
            if matches!(
                unary.operator,
                UnaryOperator::UnaryNegation | UnaryOperator::UnaryPlus
            ) =>
        {
            match &unary.argument {
                Expression::NumericLiteral(literal) => Some(is_truthy_number(literal.value)),
                _ => None,
            }
        }
        Expression::StringLiteral(literal) => Some(!literal.value.is_empty()),
        Expression::NullLiteral(_) => Some(false),
        Expression::ArrayExpression(_) | Expression::ObjectExpression(_) => Some(true),
        _ => None,
    };
    truth.is_some_and(|truth| truth != negated)
}

/// Whether a number is true as a condition: not 0 (nor -0, which a sign does not change) and not NaN.
fn is_truthy_number(value: f64) -> bool {
    value != 0.0 && !value.is_nan()
}

/// Looks for a way out of one loop in its body and its heads (its condition, and a `for`'s update: an `await` or a
/// `yield` there gives the page back each turn), never inside a function written there.
struct Exits<'a, 'o> {
    own: &'o [&'a str],
    /// Labels written inside the body, around the statement being visited.
    inner: Vec<&'a str>,
    /// Loops and `switch` statements inside the body, around the statement being visited: a `break` with no label ends
    /// the nearest one.
    breakable: usize,
    found: bool,
}

impl<'a, 'o> Exits<'a, 'o> {
    fn any(body: &Statement<'a>, heads: [Option<&Expression<'a>>; 2], own: &'o [&'a str]) -> bool {
        let mut exits = Exits {
            own,
            inner: Vec::new(),
            breakable: 0,
            found: false,
        };
        exits.visit_statement(body);
        for head in heads.into_iter().flatten() {
            exits.visit_expression(head);
        }
        exits.found
    }

    fn inside_breakable(&mut self, visit: impl FnOnce(&mut Self)) {
        self.breakable += 1;
        visit(self);
        self.breakable -= 1;
    }
}

impl<'a> Visit<'a> for Exits<'a, '_> {
    fn visit_return_statement(&mut self, _: &ReturnStatement<'a>) {
        self.found = true;
    }

    fn visit_throw_statement(&mut self, _: &ThrowStatement<'a>) {
        self.found = true;
    }

    fn visit_yield_expression(&mut self, _: &YieldExpression<'a>) {
        self.found = true;
    }

    fn visit_await_expression(&mut self, _: &AwaitExpression<'a>) {
        self.found = true;
    }

    fn visit_for_of_statement(&mut self, it: &ForOfStatement<'a>) {
        if it.r#await {
            self.found = true;
        }
        self.inside_breakable(|exits| walk::walk_for_of_statement(exits, it));
    }

    fn visit_break_statement(&mut self, it: &BreakStatement<'a>) {
        let leaves = match &it.label {
            None => self.breakable == 0,
            Some(label) => !self.inner.contains(&label.name.as_str()),
        };
        self.found |= leaves;
    }

    fn visit_continue_statement(&mut self, it: &ContinueStatement<'a>) {
        let leaves = it.label.as_ref().is_some_and(|label| {
            let name = label.name.as_str();
            !self.inner.contains(&name) && !self.own.contains(&name)
        });
        self.found |= leaves;
    }

    fn visit_labeled_statement(&mut self, it: &LabeledStatement<'a>) {
        self.inner.push(it.label.name.as_str());
        walk::walk_labeled_statement(self, it);
        self.inner.pop();
    }

    fn visit_while_statement(&mut self, it: &WhileStatement<'a>) {
        self.inside_breakable(|exits| walk::walk_while_statement(exits, it));
    }

    fn visit_do_while_statement(&mut self, it: &DoWhileStatement<'a>) {
        self.inside_breakable(|exits| walk::walk_do_while_statement(exits, it));
    }

    fn visit_for_statement(&mut self, it: &ForStatement<'a>) {
        self.inside_breakable(|exits| walk::walk_for_statement(exits, it));
    }

    fn visit_for_in_statement(&mut self, it: &ForInStatement<'a>) {
        self.inside_breakable(|exits| walk::walk_for_in_statement(exits, it));
    }

    fn visit_switch_statement(&mut self, it: &SwitchStatement<'a>) {
        self.inside_breakable(|exits| walk::walk_switch_statement(exits, it));
    }

    fn visit_function(&mut self, _: &Function<'a>, _: ScopeFlags) {}

    fn visit_arrow_function_expression(&mut self, _: &ArrowFunctionExpression<'a>) {}

    fn visit_class(&mut self, _: &Class<'a>) {}
}
