//! Safe NXB1 interpreter subset (host). No filesystem / process ops.

#![cfg(all(feature = "alloc", feature = "std"))]

extern crate alloc;

use alloc::string::String;
use alloc::vec::Vec;
use std::collections::HashMap;

use crate::nxb1::{self, Nxb1Error};

#[derive(Debug, Clone)]
pub enum Value {
    Null,
    Int(i64),
    Str(String),
    Ints(Vec<i64>),
    Strs(Vec<String>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RunError {
    Unpack(Nxb1Error),
    UnknownOp,
    BadArity,
    Type,
    Stack,
    Forbidden,
}

/// Execute bytecode with pure in-memory ops only.
pub fn run(code: &[u8], inputs: &HashMap<&str, Value>) -> Result<Value, RunError> {
    let ins = nxb1::unpack(code).map_err(RunError::Unpack)?;
    let mut stack: Vec<Value> = Vec::new();
    for i in ins {
        if i.op == 0 {
            let v = inputs.get(i.name.as_str()).cloned().ok_or(RunError::UnknownOp)?;
            stack.push(v);
            continue;
        }
        let n = i.arity as usize;
        if n > stack.len() {
            return Err(RunError::BadArity);
        }
        let args: Vec<Value> = stack.drain(stack.len() - n..).collect();
        let out = call(&i.name, &args)?;
        stack.push(out);
    }
    if stack.len() != 1 {
        return Err(RunError::Stack);
    }
    Ok(stack.pop().unwrap())
}

fn call(name: &str, args: &[Value]) -> Result<Value, RunError> {
    match name {
        "range1" => {
            let Value::Int(n) = args.get(0).ok_or(RunError::BadArity)? else {
                return Err(RunError::Type);
            };
            Ok(Value::Ints((1..=*n).collect()))
        }
        "squares" => {
            let Value::Ints(xs) = args.get(0).ok_or(RunError::BadArity)? else {
                return Err(RunError::Type);
            };
            Ok(Value::Ints(xs.iter().map(|x| x * x).collect()))
        }
        "sum_squares" => {
            let Value::Ints(xs) = args.get(0).ok_or(RunError::BadArity)? else {
                return Err(RunError::Type);
            };
            Ok(Value::Int(xs.iter().sum()))
        }
        "print_num" | "print_text" => Ok(args.get(0).cloned().unwrap_or(Value::Null)),
        "lower" => {
            let Value::Str(s) = args.get(0).ok_or(RunError::BadArity)? else {
                return Err(RunError::Type);
            };
            Ok(Value::Str(s.to_lowercase()))
        }
        "split_words" => {
            let Value::Str(s) = args.get(0).ok_or(RunError::BadArity)? else {
                return Err(RunError::Type);
            };
            Ok(Value::Strs(s.split_whitespace().map(String::from).collect()))
        }
        "positive" => {
            let Value::Ints(xs) = args.get(0).ok_or(RunError::BadArity)? else {
                return Err(RunError::Type);
            };
            Ok(Value::Ints(xs.iter().copied().filter(|x| *x > 0).collect()))
        }
        "sort_positive" => {
            let Value::Ints(mut xs) = args.get(0).cloned().ok_or(RunError::BadArity)? else {
                return Err(RunError::Type);
            };
            xs.sort();
            Ok(Value::Ints(xs))
        }
        "split_lines" => {
            let Value::Str(s) = args.get(0).ok_or(RunError::BadArity)? else {
                return Err(RunError::Type);
            };
            Ok(Value::Strs(s.lines().map(String::from).collect()))
        }
        "parse_ints" => {
            let Value::Strs(lines) = args.get(0).ok_or(RunError::BadArity)? else {
                return Err(RunError::Type);
            };
            let mut xs = Vec::new();
            for line in lines {
                if let Ok(n) = line.trim().parse::<i64>() {
                    xs.push(n);
                }
            }
            Ok(Value::Ints(xs))
        }
        "format_numbers" => {
            let Value::Ints(xs) = args.get(0).ok_or(RunError::BadArity)? else {
                return Err(RunError::Type);
            };
            let parts: Vec<String> = xs.iter().map(|n| alloc::format!("{n}")).collect();
            Ok(Value::Str(parts.join("\n")))
        }
        "count_words" => {
            let Value::Strs(words) = args.get(0).ok_or(RunError::BadArity)? else {
                return Err(RunError::Type);
            };
            // Return parallel counts as ints aligned to unique first-seen order
            let mut keys: Vec<String> = Vec::new();
            let mut counts: Vec<i64> = Vec::new();
            for w in words {
                if let Some(i) = keys.iter().position(|k| k == w) {
                    counts[i] += 1;
                } else {
                    keys.push(w.clone());
                    counts.push(1);
                }
            }
            Ok(Value::Ints(counts))
        }
        "format_counts" => {
            let Value::Ints(xs) = args.get(0).ok_or(RunError::BadArity)? else {
                return Err(RunError::Type);
            };
            Ok(Value::Str(
                xs.iter()
                    .map(|n| alloc::format!("{n}"))
                    .collect::<Vec<_>>()
                    .join(","),
            ))
        }
        // Explicitly forbidden in this safe subset
        "read_text" | "write_sorted" | "write_report" | "read_bytes" | "write_compressed"
        | "write_restored" | "write_digest" | "compress" | "decompress" => {
            Err(RunError::Forbidden)
        }
        _ => Err(RunError::UnknownOp),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    #[test]
    fn sum_squares_fixture() {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../references/NEURO-X_PROGRAM_EXECUTION_TEST/generated/sum_squares.nxb");
        let code = fs::read(path).expect("fixture");
        let mut inputs = HashMap::new();
        inputs.insert("limit", Value::Int(5));
        let v = run(&code, &inputs).expect("run");
        match v {
            Value::Int(n) => assert_eq!(n, 55), // 1+4+9+16+25
            _ => panic!("expected int"),
        }
    }

    #[test]
    fn forbid_file_ops() {
        // synthetic: read_text
        let mut b = Vec::new();
        b.extend_from_slice(b"NXB1");
        b.extend_from_slice(&2u16.to_le_bytes());
        b.extend_from_slice(&[0, 4, 0]);
        b.extend_from_slice(b"path");
        let name = b"read_text";
        b.extend_from_slice(&[1, name.len() as u8, 1]);
        b.extend_from_slice(name);
        let mut inputs = HashMap::new();
        inputs.insert("path", Value::Str(String::from("x")));
        assert!(matches!(run(&b, &inputs), Err(RunError::Forbidden)));
    }
}
