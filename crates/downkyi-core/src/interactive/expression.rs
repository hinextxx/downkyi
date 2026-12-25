//! Convert the small Stein expression grammar to data. Never execute server code.
use super::{Result, invalid};
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub(super) fn parse(
    condition: &str,
    actions: &str,
    types: &BTreeMap<String, i64>,
) -> Result<(Value, Vec<Value>)> {
    let mut p = Parser {
        rest: condition.trim(),
        types,
        budget: 96,
    };
    let test = if p.rest.is_empty() {
        Value::Null
    } else {
        p.expr(0)?
    };
    if !p.rest.is_empty() {
        return Err(invalid());
    }
    p.rest = actions.trim();
    let mut ops = Vec::new();
    while !p.rest.is_empty() {
        let key = p.variable()?;
        let op = p
            .take(&["+=", "-=", "*=", "/=", "%=", "="])
            .ok_or_else(invalid)?;
        ops.push(json!([key, op, p.expr(0)?]));
        if !p.rest.is_empty() && p.take(&[";"]).is_none() {
            return Err(invalid());
        }
    }
    Ok((test, ops))
}

struct Parser<'a> {
    rest: &'a str,
    types: &'a BTreeMap<String, i64>,
    budget: usize,
}
impl<'a> Parser<'a> {
    fn take(&mut self, tokens: &[&'static str]) -> Option<&'static str> {
        for &token in tokens {
            if let Some(tail) = self.rest.strip_prefix(token) {
                self.rest = tail.trim_start();
                return Some(token);
            }
        }
        None
    }
    fn variable(&mut self) -> Result<&'a str> {
        let end = self
            .rest
            .bytes()
            .take_while(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'$'))
            .count();
        let (key, rest) = self.rest.split_at(end);
        if !self.types.contains_key(key) {
            return Err(invalid());
        }
        self.rest = rest.trim_start();
        Ok(key)
    }
    fn expr(&mut self, min: u8) -> Result<Value> {
        self.budget = self.budget.checked_sub(1).ok_or_else(invalid)?;
        let mut left = if let Some(op) = self.take(&["!", "+", "-"]) {
            json!([format!("u{op}"), self.expr(7)?])
        } else if self.take(&["("]).is_some() {
            let v = self.expr(0)?;
            self.take(&[")"]).ok_or_else(invalid)?;
            v
        } else if self.rest.starts_with('$') {
            json!(["v", self.variable()?])
        } else {
            let end = self
                .rest
                .bytes()
                .take_while(|b| b.is_ascii_digit() || *b == b'.')
                .count();
            let (num, tail) = self.rest.split_at(end);
            self.rest = tail.trim_start();
            json!(
                num.parse::<f64>()
                    .ok()
                    .filter(|x| x.is_finite())
                    .ok_or_else(invalid)?
            )
        };
        loop {
            let saved = self.rest;
            let Some(op) = self.take(&[
                "||", "&&", "===", "!==", "==", "!=", "<=", ">=", "<", ">", "+", "-", "*", "/", "%",
            ]) else {
                break;
            };
            let precedence = match op {
                "||" => 1,
                "&&" => 2,
                "==" | "!=" | "===" | "!==" => 3,
                "<" | ">" | "<=" | ">=" => 4,
                "+" | "-" => 5,
                _ => 6,
            };
            if precedence < min {
                self.rest = saved;
                break;
            }
            left = json!([op, left, self.expr(precedence + 1)?]);
        }
        Ok(left)
    }
}
