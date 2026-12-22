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

/// The primitive a boxed type wraps.
fn unboxed(spec: &str) -> Option<&'static str> {
    Some(match spec {
        "java.lang.Boolean" => "boolean",
        "java.lang.Byte" => "byte",
        "java.lang.Character" => "char",
        "java.lang.Short" => "short",
        "java.lang.Integer" => "int",
        "java.lang.Long" => "long",
        "java.lang.Float" => "float",
        "java.lang.Double" => "double",
        _ => return None,
    })
}

/// A type narrower than `int` takes the `int` candidates that fit, and its own ends.
fn narrow(ints: &[i64], min: i64, max: i64) -> Vec<Value> {
    let mut numbers: Vec<i64> = ints
        .iter()
        .copied()
        .filter(|n| (min..=max).contains(n))
        .chain([min, max])
        .collect();
    numbers.sort_by_key(|&n| (n.unsigned_abs(), n));
    numbers.dedup();
    numbers.into_iter().map(Value::from).collect()
}

// Common range ends come first, then numeric hints as code points, then the rest of ASCII.
fn characters(hints: &[i64]) -> Vec<Value> {
    let mut chars = vec![
        'A', 'a', '0', 'z', 'Z', '9', ' ', '\n', '\0', 'é', '\u{ffff}',
    ];
    for &n in hints {
        for code in [n.saturating_sub(1), n, n.saturating_add(1)] {
            if let Ok(code) = u16::try_from(code)
                && let Some(c) = char::from_u32(code.into())
                && !chars.contains(&c)
            {
                chars.push(c);
            }
        }
    }
    for c in (0..128u8).map(char::from) {
        if !chars.contains(&c) {
            chars.push(c);
        }
    }
    chars.into_iter().map(|c| json!(c.to_string())).collect()
}

// Finite values are JSON numbers. JSON has no NaN or infinity, so those travel as text.
fn reals(hints: &[i64], decimals: &[f64], single: bool) -> Vec<Value> {
    let (tiny, max) = if single {
        (f32::from_bits(1).into(), f32::MAX.into())
    } else {
        (f64::from_bits(1), f64::MAX)
    };
    let mut numbers = vec![0.0, -0.0, 1.0, -1.0, tiny, max, -max];
    // Ordinary values, where rounding and truncation disagree.
    for n in [0.5, 1.5, 2.5, 3.7, 100.0, 1000.0] {
        numbers.extend([n, -n]);
    }
    for n in decimals
        .iter()
        .copied()
        .chain(hints.iter().map(|&n| n as f64))
    {
        // A hint and its neighbors tell `>` from `>=`.
        if single {
            let n = n as f32;
            numbers.extend([n.next_down(), n, n.next_up()].map(f64::from));
        } else {
            numbers.extend([n.next_down(), n, n.next_up()]);
        }
    }
    numbers.retain(|n| n.is_finite());
    numbers.sort_by(|a, b| {
        a.abs()
            .total_cmp(&b.abs())
            .then(a.is_sign_negative().cmp(&b.is_sign_negative()))
    });
    numbers.dedup_by_key(|n| n.to_bits());
    let mut values: Vec<Value> = numbers.into_iter().map(Value::from).collect();
    // Early in the list, so that the row limit cannot cut them.
    values.splice(1..1, [json!("NaN"), json!("Infinity"), json!("-Infinity")]);
    values
}

/// Byte contents as signed values, the way Java prints them: none, single bytes, short runs, every
/// byte, and lengths around numeric hints. A buffer also starts past 0 for some of them.
fn buffers(hints: &[i64], positions: bool) -> Vec<Value> {
    let mut contents: Vec<Vec<i8>> = vec![
        vec![],
        vec![0],
        vec![1],
        vec![-1],
        vec![127],
        vec![-128],
        vec![13, 10],
        vec![65, 66, 67],
        vec![0; 4],
        (1..=8).collect(),
        (i8::MIN..=i8::MAX).collect(),
    ];
    // Bytes, position and limit of buffers that do not span their bytes.
    let mut windows = Vec::new();
    if positions {
        for bytes in [&contents[6], &contents[7], &contents[9]] {
            let end = bytes.len();
            for (position, limit) in [(1, end), (0, end - 1), (1, end - 1)] {
                windows.push(json!({"position": position, "limit": limit, "bytes": bytes}));
            }
        }
        let long = &contents[10];
        windows.push(json!({"position": 1, "limit": long.len() - 1, "bytes": long}));
    }
    let fitting = || hints.iter().filter(|n| (-128..=1024).contains(*n));
    // Lengths first, so that a truncated plan keeps them however many byte hints follow.
    for &n in fitting().take(16) {
        for length in [n - 1, n, n + 1] {
            if (0..=1025).contains(&length) {
                contents.push((0..length).map(|i| i as i8).collect());
            }
        }
    }
    // Alone, and repeated for checks that need a longer input. Short, so many hints fit.
    for &n in fitting().filter(|n| **n <= 255).take(64) {
        let byte = n as u8 as i8;
        contents.push(vec![byte]);
        contents.push(vec![byte; 8]);
    }
    let mut seen = BTreeSet::new();
    contents.retain(|bytes| seen.insert(bytes.clone()));
    let mut values: Vec<Value> = contents.into_iter().map(|bytes| json!(bytes)).collect();
    // Early in the list, so that the row limit cannot cut them.
    values.splice(1..1, [Value::Null].into_iter().chain(windows));
    values
}

fn domain(
    spec: &str,
    ints: &[i64],
    longs: &[i64],
    lengths: &[i64],
    decimals: &[f64],
) -> Result<Vec<Value>> {
    if let Some(primitive) = unboxed(spec) {
        let mut values = domain(primitive, ints, longs, lengths, decimals)?;
        values.insert(1, Value::Null);
        return Ok(values);
    }
    match spec {
        "int" | "long" => {
            let mut numbers = if spec == "int" { ints } else { longs }.to_vec();
            numbers.sort_by_key(|n| n.unsigned_abs());
            Ok(numbers.into_iter().map(Value::from).collect())
        }
        "boolean" => Ok(vec![json!(false), json!(true)]),
        "byte" => {
            let all: Vec<i64> = (i8::MIN.into()..=i8::MAX.into()).collect();
            Ok(narrow(&all, i8::MIN.into(), i8::MAX.into()))
        }
        "short" => {
            // The seeded random `int` values rarely fit, so they are also wrapped into range.
            let wrapped = ints.iter().map(|&n| i64::from(n as i16));
            let all: Vec<i64> = ints.iter().copied().chain(wrapped).collect();
            Ok(narrow(&all, i16::MIN.into(), i16::MAX.into()))
        }
        "char" => Ok(characters(lengths)),
        "float" => Ok(reals(lengths, decimals, true)),
        "double" => Ok(reals(lengths, decimals, false)),
        "byte[]" => Ok(buffers(lengths, false)),
        "java.nio.ByteBuffer" => Ok(buffers(lengths, true)),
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
                || unboxed(name).is_some()
                || matches!(
                    name,
                    "int" | "long" | "boolean" | "byte" | "short" | "char" | "float" | "double"
                )
                || matches!(name, "java.lang.String" | "java.nio.ByteBuffer" | "byte[]")
                || names.contains('=')
            {
                return Err("unsupported parameter".into());
            }
            let mut variants: Vec<_> = names
                .split('|')
                .filter(|v| !v.is_empty())
                .map(Value::from)
                .collect();
            // "!" marks the constant that receives the call, which is never null.
            if !name.starts_with('!') {
                variants.push(Value::Null);
            }
            Ok(variants)
        }
    }
}

/// The inputs for an object, from `class(types;of;its;constructor)`, and whether some were left out.
fn objects(
    spec: &str,
    ints: &[i64],
    longs: &[i64],
    lengths: &[i64],
    decimals: &[f64],
) -> Result<(Vec<Value>, bool)> {
    let invalid = "unsupported parameter";
    let parts = spec.strip_suffix(')').and_then(|s| s.split_once('('));
    let (class, inner) = parts.ok_or(invalid)?;
    // Its constructor takes plain values only.
    if class.is_empty() || inner.contains(['(', ')', ',']) {
        return Err(invalid.into());
    }
    let built = Cases::plan(&inner.replace(';', ","), ints, longs, lengths, decimals)?;
    let mut values = built
        .rows
        .into_iter()
        .map(|row| json!({"object":class,"arguments":row}))
        .collect::<Vec<_>>();
    values.insert(1.min(values.len()), Value::Null);
    Ok((values, built.truncated))
}

/// The parameter types of a method, without the constants of its enums or what builds its objects.
pub fn signature(spec: &str) -> String {
    spec.split(',')
        .map(|p| p.split(['=', '(']).next().unwrap_or_default())
        .map(|p| p.trim_start_matches('!'))
        .collect::<Vec<_>>()
        .join(",")
}

fn hex(out: &mut String, bytes: impl Iterator<Item = u8>) {
    use std::fmt::Write;
    for b in bytes {
        write!(out, "{b:02x}").unwrap();
    }
}

// Signed Java bytes as the bits they are.
fn signed(bytes: &[Value]) -> impl Iterator<Item = u8> {
    bytes.iter().filter_map(Value::as_i64).map(|n| n as u8)
}

/// One value as the helper reads it.
fn encode(data: &mut String, value: &Value) {
    match value {
        Value::Null => data.push('~'),
        Value::String(s) => {
            data.push('x');
            hex(data, s.bytes());
        }
        Value::Array(bytes) => {
            data.push('b');
            hex(data, signed(bytes));
        }
        // "o" and the constructor arguments.
        Value::Object(built) if built.contains_key("object") => {
            data.push('o');
            let arguments = built["arguments"].as_array().map(Vec::as_slice);
            for (i, argument) in arguments.unwrap_or_default().iter().enumerate() {
                if i > 0 {
                    data.push(';');
                }
                encode(data, argument);
            }
        }
        Value::Object(buffer) => {
            data.push('b');
            let bytes = buffer["bytes"].as_array().map(Vec::as_slice);
            hex(data, signed(bytes.unwrap_or_default()));
            data.push('@');
            data.push_str(&buffer["position"].to_string());
            data.push('/');
            data.push_str(&buffer["limit"].to_string());
        }
        _ => data.push_str(&value.to_string()),
    }
}

impl Cases {
    pub fn plan(
        spec: &str,
        ints: &[i64],
        longs: &[i64],
        lengths: &[i64],
        decimals: &[f64],
    ) -> Result<Self> {
        if spec.len() > 8192
            || spec
                .split(['=', ',', '|', '(', ';', ')'])
                .any(|t| t.len() > 256)
        {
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
        // Whether an object has more inputs than were planned for it.
        let mut cut = false;
        let domains = params
            .iter()
            .map(|p| {
                if !p.contains('(') {
                    return domain(p, ints, longs, lengths, decimals);
                }
                let (values, left_out) = objects(p, ints, longs, lengths, decimals)?;
                cut |= left_out;
                Ok(values)
            })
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
                            || match unboxed(params[i]).unwrap_or(params[i]) {
                                "boolean" => true,
                                "int" | "long" | "byte" | "short" => v
                                    .as_i64()
                                    .is_some_and(|n| lengths.iter().any(|b| b.abs_diff(n) <= 1)),
                                "float" | "double" => v.as_f64().is_some_and(|n| {
                                    decimals
                                        .iter()
                                        .copied()
                                        .chain(lengths.iter().map(|&h| h as f64))
                                        .any(|h| (h - n).abs() <= 1.0)
                                }),
                                "char" | "java.lang.String" => *k <= 3,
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
        let truncated = cut || selected.len() < total;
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
                encode(&mut data, v);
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
    fn an_object_input_is_built_from_its_constructor_arguments() {
        let spec = "demo.Money(int;java.lang.String),boolean";
        assert_eq!(signature(spec), "demo.Money,boolean");
        let cases = Cases::plan(spec, &[0, 1], &[], &[], &[]).unwrap();
        let built = |row: &Vec<Value>| row[0]["object"] == "demo.Money";
        assert!(cases.rows.iter().any(built));
        assert!(cases.rows.iter().any(|row| row[0].is_null()));
        let pair = json!({"object":"demo.Money","arguments":[1, "A"]});
        assert!(cases.rows.iter().any(|row| row[0] == pair));
        let line = |row: &[Value]| {
            let one = Cases {
                rows: vec![row.to_vec()],
                truncated: false,
                signature: String::new(),
            };
            one.wire()
        };
        assert_eq!(line(&[pair, json!(true)]), "o1;x41,true\n");
        assert_eq!(line(&[Value::Null, json!(false)]), "~,false\n");
        let empty = json!({"object":"demo.Tag","arguments":[]});
        assert_eq!(line(&[empty]), "o\n");
        assert!(Cases::plan("demo.A(demo.B(int))", &[0], &[], &[], &[]).is_err());
    }

    #[test]
    fn a_constant_that_receives_the_call_is_never_null() {
        let spec = "!demo.Level=LOW|HIGH,int";
        assert_eq!(signature(spec), "demo.Level,int");
        let cases = Cases::plan(spec, &[0], &[], &[], &[]).unwrap();
        assert!(cases.rows.iter().all(|row| row[0].is_string()));
        assert_eq!(cases.rows.len(), 2);
    }

    #[test]
    fn typed_wire_and_cartesian() {
        let cases = Cases::plan("Tier=BASIC|VIP,boolean,int", &[0, 1], &[], &[], &[]).unwrap();
        assert_eq!(cases.rows.len(), 12);
        assert!(cases.wire().contains("x564950,true,1\n"));
        assert!(!cases.truncated);
        let strings = Cases::plan("java.lang.String", &[], &[], &[37], &[]).unwrap();
        assert!(strings.wire().contains("x0a\n"));
        assert!(strings.wire().contains("~\n"));
        assert!(strings.rows.contains(&vec![json!("A".repeat(37))]));
    }
    #[test]
    fn ordinary_values_are_sampled() {
        let ints = crate::inputs::generate("combined", &[], true);
        let values = |spec: &str| {
            let plan = Cases::plan(spec, &ints, &[], &[], &[]).unwrap();
            plan.rows
                .into_iter()
                .map(|r| r[0].clone())
                .collect::<Vec<_>>()
        };
        for c in [",", ";", "_"] {
            assert!(values("char").contains(&json!(c)), "{c}");
        }
        for n in [2.5, -1.5, 3.7, 100.0] {
            assert!(values("double").contains(&json!(n)), "{n}");
            assert!(values("float").contains(&json!(n)), "{n}");
        }
        assert_eq!(values("byte").len(), 256);
        assert!(values("short").len() > 60);
    }
    #[test]
    fn many_hints_keep_null_and_the_special_reals() {
        let hints = (0..300).collect::<Vec<_>>();
        for (spec, wanted) in [
            ("java.lang.Integer,java.lang.Integer", vec![Value::Null]),
            (
                "double",
                vec![json!("NaN"), json!("Infinity"), json!("-Infinity")],
            ),
        ] {
            let plan = Cases::plan(spec, &hints, &[], &hints, &[]).unwrap();
            assert!(plan.truncated);
            for value in wanted {
                for column in 0..plan.rows[0].len() {
                    assert!(
                        plan.rows.iter().any(|r| r[column] == value),
                        "{spec} {column} {value}"
                    );
                }
            }
        }
    }
    #[test]
    fn byte_buffers_cover_lengths_near_hints_and_later_positions() {
        let bytes = Cases::plan("byte[]", &[], &[], &[126], &[]).unwrap().wire();
        let lines: Vec<_> = bytes.lines().collect();
        for wanted in ["~", "b", "b7e", "bff"] {
            assert!(lines.contains(&wanted), "{wanted}");
        }
        for length in [125, 126, 127] {
            assert!(lines.iter().any(|l| l.len() == 1 + 2 * length), "{length}");
        }
        let buffers = Cases::plan("java.nio.ByteBuffer", &[], &[], &[], &[]).unwrap();
        assert!(buffers.wire().contains("b0d0a@1/2\n"));
        assert!(!bytes.contains('@'));
    }
    #[test]
    fn byte_hints_reach_negative_values_and_longer_arrays() {
        let wire = Cases::plan("byte[]", &[], &[], &[66, -86, 170], &[])
            .unwrap()
            .wire();
        for wanted in ["baa", "b4242424242424242", "baaaaaaaaaaaaaaaa"] {
            assert!(wire.lines().any(|l| l == wanted), "{wanted}");
        }
    }
    #[test]
    fn byte_hints_past_the_sixteenth_and_limits_on_long_buffers_are_sampled() {
        let hints = (0..20).chain([126]).collect::<Vec<_>>();
        let wire = Cases::plan("byte[]", &[], &[], &hints, &[]).unwrap().wire();
        for wanted in ["b7e", "b7e7e7e7e7e7e7e7e"] {
            assert!(wire.lines().any(|l| l == wanted), "{wanted}");
        }
        let buffers = Cases::plan("java.nio.ByteBuffer", &[], &[], &[], &[]).unwrap();
        let wire = buffers.wire();
        assert!(
            wire.lines().any(|l| l.len() > 512 && l.ends_with("@1/255")),
            "no window on the long buffer"
        );
    }
    #[test]
    fn lengths_near_hints_stay_ahead_of_many_byte_hints() {
        // A truncated plan only takes the first values of each column.
        let hints = (1..=64).collect::<Vec<_>>();
        let wire = Cases::plan("byte[]", &[], &[], &hints, &[]).unwrap().wire();
        let at = wire
            .lines()
            .position(|l| l == "b000102030405060708090a0b0c");
        assert!(at.is_some_and(|at| at < 100), "{at:?}");
    }
    #[test]
    fn large_product_is_bounded() {
        let nums = (0..100).collect::<Vec<_>>();
        let plan = Cases::plan("long,long,long,long", &[], &nums, &[], &[]).unwrap();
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
        let empty = Cases::plan("", &[], &[], &[], &[]).unwrap();
        assert_eq!(empty.signature, "");
        assert_eq!(empty.rows, vec![Vec::<Value>::new()]);
        assert_eq!(empty.wire(), "\n");
        assert_eq!(empty.input(0), json!([]));
        assert!(!empty.truncated);
        for bad in [",", ",int", "int,", "int,int,int,int,int,int,int,int,int"] {
            assert!(Cases::plan(bad, &[], &[], &[], &[]).is_err(), "{bad}");
        }
        let combined = Cases::plan("int,boolean", &[5], &[], &[], &[]).unwrap();
        assert_eq!(combined.split_input(0, 1), (json!(5), json!(false)));
        let eight = Cases::plan("int,int,int,int,int,int,int,int", &[0, 1], &[], &[], &[]).unwrap();
        assert_eq!(eight.rows.len(), 256);
        let no_method = Cases::plan("int", &[7], &[], &[], &[]).unwrap();
        assert_eq!(no_method.split_input(0, 1), (json!(7), json!([])));
    }
}
