// Plan bounded, repeatable cases in Rust. Java only converts the wire values.
use crate::Result;
use serde_json::{Value, json};
use std::collections::BTreeSet;

const LIMIT: usize = 400;

pub struct Cases {
    pub rows: Vec<Vec<Value>>,
    pub truncated: bool,
    pub signature: String,
}

fn domain(spec: &str, ints: &[i64], longs: &[i64], lengths: &[i64]) -> Result<Vec<Value>> {
    match spec {
        "int" | "long" => {
            let mut numbers = if spec == "int" { ints } else { longs }.to_vec();
            numbers.sort_by_key(|n| n.unsigned_abs());
            Ok(numbers.into_iter().map(Value::from).collect())
        }
        "boolean" => Ok(vec![json!(false), json!(true)]),
        "java.lang.String" => {
            let mut strings = vec![
                json!("A"),
                json!(""),
                Value::Null,
                json!("a"),
                json!("AA"),
                json!("ABA"),
                json!(" "),
                json!("0"),
                json!("#,##0.#"),
                json!("😀"),
                json!("\n"),
                json!("\u{0}"),
                json!("é"),
            ];
            for &n in lengths {
                for len in [n.saturating_sub(1), n, n.saturating_add(1)] {
                    if (1..=256).contains(&len) {
                        let s = json!("A".repeat(len as usize));
                        if !strings.contains(&s) {
                            strings.push(s)
                        }
                    }
                }
            }
            Ok(strings)
        }
        _ => {
            let (name, names) = spec.split_once('=').ok_or("unsupported parameter")?;
            if name.is_empty()
                || matches!(name, "int" | "long" | "boolean" | "java.lang.String")
                || names.contains('=')
            {
                return Err("unsupported parameter".into());
            }
            let mut variants: Vec<_> = names
                .split('|')
                .filter(|v| !v.is_empty())
                .map(Value::from)
                .collect();
            variants.push(Value::Null);
            Ok(variants)
        }
    }
}

/// The parameter types of a method, without the constants of its enums.
pub fn signature(spec: &str) -> String {
    spec.split(',')
        .map(|p| p.split('=').next().unwrap_or_default())
        .collect::<Vec<_>>()
        .join(",")
}

impl Cases {
    pub fn plan(spec: &str, ints: &[i64], longs: &[i64], lengths: &[i64]) -> Result<Self> {
        if spec.len() > 8192 || spec.split(['=', ',', '|']).any(|token| token.len() > 256) {
            return Err("method descriptor exceeds typed pilot limits".into());
        }
        // No parameters leaves one empty row, so the method still runs once.
        let params = if spec.is_empty() {
            Vec::new()
        } else {
            spec.split(',').collect::<Vec<_>>()
        };
        if params.len() > 8 {
            return Err("unsupported arity".into());
        }
        let signature = signature(spec);
        let domains = params
            .iter()
            .map(|p| domain(p, ints, longs, lengths))
            .collect::<Result<Vec<_>>>()?;
        let sizes = domains.iter().map(Vec::len).collect::<Vec<_>>();
        if sizes.contains(&0) {
            return Err("empty parameter domain".into());
        }
        let total = sizes.iter().fold(1usize, |n, v| n.saturating_mul(*v));
        let mut selected = BTreeSet::new();
        // Exercise edited thresholds with all boolean/enum modes before random numbers.
        let priority = domains
            .iter()
            .enumerate()
            .map(|(i, d)| {
                d.iter()
                    .enumerate()
                    .filter(|(k, v)| {
                        *k == 0
                            || match params[i] {
                                "boolean" => true,
                                "int" | "long" => v
                                    .as_i64()
                                    .is_some_and(|n| lengths.iter().any(|b| b.abs_diff(n) <= 1)),
                                "java.lang.String" => *k <= 3,
                                _ => true,
                            }
                    })
                    .map(|(k, _)| k)
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>();
        let count = priority
            .iter()
            .fold(1usize, |n, v| n.saturating_mul(v.len()));
        for mut n in 0..count.min(LIMIT / 3) {
            selected.insert(
                priority
                    .iter()
                    .map(|p| {
                        let v = p[n % p.len()];
                        n /= p.len();
                        v
                    })
                    .collect::<Vec<_>>(),
            );
        }
        // Sweep every dimension, then rotate the other dimensions across pairs.
        // Small products are exhaustive. Large ones never allocate the Cartesian product.
        for offset in 0..sizes.iter().copied().max().unwrap_or(0) {
            for (column, &size) in sizes.iter().enumerate() {
                if offset < size && selected.len() < LIMIT {
                    let mut row = vec![0; sizes.len()];
                    row[column] = offset;
                    selected.insert(row);
                }
            }
        }
        if total <= LIMIT {
            for n in 0..total {
                let mut k = n;
                selected.insert(
                    sizes
                        .iter()
                        .map(|s| {
                            let v = k % s;
                            k /= s;
                            v
                        })
                        .collect(),
                );
            }
        } else {
            'fill: for round in 0..LIMIT {
                let before = selected.len();
                for i in 0..sizes.len() {
                    for j in i + 1..sizes.len() {
                        for a in 0..sizes[i].max(sizes[j]) {
                            if selected.len() == LIMIT {
                                break 'fill;
                            }
                            let mut row = vec![0; sizes.len()];
                            row[i] = a % sizes[i];
                            row[j] = (a + round) % sizes[j];
                            selected.insert(row);
                        }
                    }
                }
                if selected.len() == before {
                    break;
                }
            }
        }
        let truncated = selected.len() < total;
        let rows = selected
            .into_iter()
            .map(|idx| {
                idx.into_iter()
                    .enumerate()
                    .map(|(i, k)| domains[i][k].clone())
                    .collect()
            })
            .collect();
        Ok(Self {
            signature,
            rows,
            truncated,
        })
    }

    pub fn input(&self, index: usize) -> Value {
        Self::format_slice(&self.rows[index])
    }

    pub fn split_input(&self, index: usize, ctor_arity: usize) -> (Value, Value) {
        let (ctor, method) = self.rows[index].split_at(ctor_arity);
        (Self::format_slice(ctor), Self::format_slice(method))
    }

    fn format_slice(values: &[Value]) -> Value {
        if values.len() == 1 {
            values[0].clone()
        } else {
            Value::Array(values.to_vec())
        }
    }

    pub fn wire(&self) -> String {
        let mut data = String::new();
        for row in &self.rows {
            for (i, v) in row.iter().enumerate() {
                if i > 0 {
                    data.push(',')
                }
                match v {
                    Value::Null => data.push('~'),
                    Value::String(s) => {
                        data.push('x');
                        for b in s.as_bytes() {
                            use std::fmt::Write;
                            write!(data, "{b:02x}").unwrap();
                        }
                    }
                    _ => data.push_str(&v.to_string()),
                }
            }
            data.push('\n');
        }
        data
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn typed_wire_and_cartesian() {
        let cases = Cases::plan("Tier=BASIC|VIP,boolean,int", &[0, 1], &[], &[]).unwrap();
        assert_eq!(cases.rows.len(), 12);
        assert!(cases.wire().contains("x564950,true,1\n"));
        assert!(!cases.truncated);
        let strings = Cases::plan("java.lang.String", &[], &[], &[37]).unwrap();
        assert!(strings.wire().contains("x0a\n"));
        assert!(strings.wire().contains("~\n"));
        assert!(strings.rows.contains(&vec![json!("A".repeat(37))]));
    }
    #[test]
    fn large_product_is_bounded() {
        let nums = (0..100).collect::<Vec<_>>();
        let plan = Cases::plan("long,long,long,long", &[], &nums, &[]).unwrap();
        assert_eq!(plan.rows.len(), LIMIT);
        assert!(plan.truncated);
    }
    #[test]
    fn zero_arg_and_malformed_specs() {
        assert_eq!(signature(""), "");
        assert_eq!(
            signature("int,Tier=A|B,java.lang.String"),
            "int,Tier,java.lang.String"
        );
        let empty = Cases::plan("", &[], &[], &[]).unwrap();
        assert_eq!(empty.signature, "");
        assert_eq!(empty.rows, vec![Vec::<Value>::new()]);
        assert_eq!(empty.wire(), "\n");
        assert_eq!(empty.input(0), json!([]));
        assert!(!empty.truncated);
        for bad in [",", ",int", "int,", "int,int,int,int,int,int,int,int,int"] {
            assert!(Cases::plan(bad, &[], &[], &[]).is_err(), "{bad}");
        }
        let combined = Cases::plan("int,boolean", &[5], &[], &[]).unwrap();
        assert_eq!(combined.split_input(0, 1), (json!(5), json!(false)));
        let eight = Cases::plan("int,int,int,int,int,int,int,int", &[0, 1], &[], &[]).unwrap();
        assert_eq!(eight.rows.len(), 256);
        let no_method = Cases::plan("int", &[7], &[], &[]).unwrap();
        assert_eq!(no_method.split_input(0, 1), (json!(7), json!([])));
    }
}
