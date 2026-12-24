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
pub(crate) fn unboxed(spec: &str) -> Option<&'static str> {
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

/// 2026-01-15 counted in days from 1970-01-01: a day in the middle of a month, in no special year.
const BASE_DAY: i64 = 20_468;

/// The date so many days after 1970-01-01, as Java writes it.
fn date(days: i64) -> String {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let of_era = z.rem_euclid(146_097);
    let year = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year + year / 4 - year / 100);
    // Months count from March, so that the leap day comes last.
    let month = (5 * of_year + 2) / 153;
    let day = of_year - (153 * month + 2) / 5 + 1;
    let month = if month < 10 { month + 3 } else { month - 9 };
    let year = year + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}

/// The time so many seconds after 1970-01-01T00:00, as `LocalDateTime` writes it.
fn date_time(seconds: i64) -> String {
    let day = date(seconds.div_euclid(86_400));
    let of_day = seconds.rem_euclid(86_400);
    let (hour, minute, second) = (of_day / 3600, of_day / 60 % 60, of_day % 60);
    match second {
        0 => format!("{day}T{hour:02}:{minute:02}"),
        _ => format!("{day}T{hour:02}:{minute:02}:{second:02}"),
    }
}

/// The same time as `Instant` writes it, which never leaves the seconds out.
fn instant(seconds: i64) -> String {
    let time = date_time(seconds);
    let zero = if seconds.rem_euclid(60) == 0 {
        ":00"
    } else {
        ""
    };
    format!("{time}{zero}Z")
}

/// The numbers in the code that could count days, hours or minutes.
fn spans(hints: &[i64], most: usize) -> Vec<i64> {
    let mut spans: Vec<i64> = hints
        .iter()
        .copied()
        .filter(|n| (2..=3650).contains(n))
        .collect();
    spans.sort_unstable();
    spans.dedup();
    spans.truncate(most);
    spans
}

/// The values in this order, each once, with null second.
fn distinct(all: impl IntoIterator<Item = String>) -> Vec<Value> {
    let mut values: Vec<Value> = Vec::new();
    for value in all.into_iter().map(Value::from) {
        if !values.contains(&value) {
            values.push(value);
        }
    }
    values.insert(1.min(values.len()), Value::Null);
    values
}

/// Days at the ends of a month, a year and February, as far from the first as the code counts, and
/// the days and months the code names.
fn dates(hints: &[i64]) -> Vec<Value> {
    let fixed = [
        BASE_DAY,
        BASE_DAY + 1,
        BASE_DAY - 1,
        BASE_DAY + 16, // 2026-01-31
        BASE_DAY + 17,
        BASE_DAY - 15, // 2025-12-31
        19_782,        // 2024-02-29
        0,
    ];
    let spans = spans(hints, 6);
    let near = spans
        .iter()
        .flat_map(|&n| [n - 1, n, n + 1].map(|off| BASE_DAY + off));
    // A day of January, or the first day of a month, both of 2026.
    let first = BASE_DAY - 14;
    let months = [0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334];
    let named = spans.iter().filter(|&&n| n <= 31).flat_map(|&n| {
        let month = months.get(n as usize - 1).map(|days| first + days);
        [Some(first + n - 1), month].into_iter().flatten()
    });
    distinct(fixed.into_iter().chain(near).chain(named).map(date))
}

/// Months at the ends of a year and February, as far from the first as the code counts, and the
/// month of the year the code names.
fn months(hints: &[i64]) -> Vec<Value> {
    // Months since January of year 0.
    let base = 2026 * 12;
    let fixed = [base, base + 1, base - 1, base + 11, 2024 * 12 + 1];
    let spans = spans(hints, 6);
    let near = spans
        .iter()
        .flat_map(|&n| [n - 1, n, n + 1].map(|off| base + off));
    let named = spans.iter().filter(|&&n| n <= 12).map(|&n| base + n - 1);
    let write = |n: i64| format!("{:04}-{:02}", n / 12, n % 12 + 1);
    distinct(fixed.into_iter().chain(near).chain(named).map(write))
}

/// Times around midday and midnight, and as far from the first as the code counts in minutes,
/// hours or days.
fn times(hints: &[i64], write: fn(i64) -> String) -> Vec<Value> {
    let midnight = BASE_DAY * 86_400;
    let base = midnight + 12 * 3600;
    let fixed = [
        base,
        base + 1,
        base - 1,
        midnight,
        midnight + 86_399,
        base + 16 * 86_400,
        midnight - 14 * 86_400 - 1, // the last second of 2025
        0,
    ];
    let spans = spans(hints, 4);
    let near = spans.iter().flat_map(|&n| {
        [60, 3600, 86_400]
            .into_iter()
            .flat_map(move |unit| [-1, 0, 1].map(|off| base + n * unit + off))
    });
    // An hour of the day.
    let named = spans
        .iter()
        .filter(|&&n| n < 24)
        .flat_map(|&n| [-1, 0].map(|off| midnight + n * 3600 + off));
    distinct(fixed.into_iter().chain(near).chain(named).map(write))
}

/// A whole number of hundredths, as `BigDecimal` writes it.
fn hundredths(n: i64) -> String {
    let sign = if n < 0 { "-" } else { "" };
    let n = n.unsigned_abs();
    match n % 100 {
        0 => format!("{sign}{}", n / 100),
        rest => format!("{sign}{}.{rest:02}", n / 100),
    }
}

/// A few ordinary amounts, and each number in the code with a hundredth less and more.
fn amounts(literals: &[i64], decimals: &[f64]) -> Vec<Value> {
    let fixed = [0, 100, -100, 1, 10_000, 100_000_000].map(hundredths);
    let numbers = decimals
        .iter()
        .copied()
        .chain(literals.iter().map(|&n| n as f64));
    let near = numbers.filter(|n| n.abs() <= 1e12).take(12).flat_map(|n| {
        let whole = (n * 100.0).round() as i64;
        // A number with more places than two is also taken as it is.
        let exact = ((n * 100.0 - (n * 100.0).round()).abs() > 1e-6).then(|| n.to_string());
        exact
            .into_iter()
            .chain([whole, whole - 1, whole + 1].map(hundredths))
    });
    distinct(fixed.into_iter().chain(["0.005".into()]).chain(near))
}

fn domain(
    spec: &str,
    ints: &[i64],
    longs: &[i64],
    lengths: &[i64],
    decimals: &[f64],
    names: &[String],
) -> Result<Vec<Value>> {
    if let Some(primitive) = unboxed(spec) {
        let mut values = domain(primitive, ints, longs, lengths, decimals, names)?;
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
        "java.math.BigDecimal" => Ok(amounts(lengths, decimals)),
        "java.time.LocalDate" => Ok(dates(lengths)),
        "java.time.LocalDateTime" => Ok(times(lengths, date_time)),
        "java.time.Instant" => Ok(times(lengths, instant)),
        "java.time.YearMonth" => Ok(months(lengths)),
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
            for name in names.iter().map(|n| json!(n)) {
                if !strings.contains(&name) {
                    strings.push(name)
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

/// A few values of a plain type for scenarios, where values have to meet: two ids, close times,
/// and the numbers in the code.
pub(crate) fn pool(spec: &str, literals: &[i64], decimals: &[f64]) -> Result<Vec<Value>> {
    let spec = unboxed(spec).unwrap_or(spec);
    let noon = BASE_DAY * 86_400 + 12 * 3600;
    let near = |most: usize| literals.iter().copied().take(most);
    let numbers = |min: i64, max: i64| {
        let around = near(4).flat_map(|n| [n.saturating_sub(1), n.saturating_add(1)]);
        let all = [1, 0, 2, -1].into_iter().chain(near(8)).chain(around);
        all.filter(|n| (min..=max).contains(n))
            .map(Value::from)
            .collect::<Vec<_>>()
    };
    let mut values: Vec<Value> = match spec {
        "boolean" => vec![json!(false), json!(true)],
        "byte" => numbers(i8::MIN.into(), i8::MAX.into()),
        "short" => numbers(i16::MIN.into(), i16::MAX.into()),
        "int" => numbers(i32::MIN.into(), i32::MAX.into()),
        "long" => numbers(i64::MIN, i64::MAX),
        "char" | "java.lang.String" => vec![json!("a"), json!("b")],
        "float" | "double" => {
            let named = decimals.iter().copied().take(8);
            let named = named.chain(near(8).map(|n| n as f64));
            [1.0, 0.0, 2.5]
                .into_iter()
                .chain(named)
                .map(Value::from)
                .collect()
        }
        "java.math.BigDecimal" => {
            let fixed = ["1", "10", "0", "100"].map(str::to_owned).into_iter();
            let named = decimals.iter().take(8).map(f64::to_string);
            let named = named.chain(near(8).map(|n| n.to_string()));
            fixed.chain(named).map(Value::from).collect()
        }
        "java.time.LocalDate" => {
            let spans = spans(literals, 4).into_iter().flat_map(|n| [n, n + 1]);
            let days = [0, 1, 8, 31].into_iter().chain(spans);
            days.map(|n| date(BASE_DAY + n).into()).collect()
        }
        "java.time.LocalDateTime" | "java.time.Instant" => {
            let write = if spec == "java.time.Instant" {
                instant
            } else {
                date_time
            };
            let spans = spans(literals, 3);
            let spans = spans
                .into_iter()
                .flat_map(|n| [60, 3600, 86_400].into_iter().map(move |unit| n * unit + 1));
            let after = [0, 60, 300, 86_400].into_iter().chain(spans);
            after.map(|n| write(noon + n).into()).collect()
        }
        "java.time.YearMonth" => vec![json!("2026-01"), json!("2026-02"), json!("2027-01")],
        other => {
            let all = domain(other, &[], &[], literals, decimals, &[])?;
            all.into_iter().filter(|v| !v.is_null()).take(4).collect()
        }
    };
    let mut seen = Vec::new();
    values.retain(|v| {
        !seen.contains(v) && {
            seen.push(v.clone());
            true
        }
    });
    Ok(values)
}

/// The inputs for an object, from `class(types;of;its;constructor)`, and whether some were left out.
fn objects(
    spec: &str,
    ints: &[i64],
    longs: &[i64],
    lengths: &[i64],
    decimals: &[f64],
    names: &[String],
) -> Result<(Vec<Value>, bool)> {
    let invalid = "unsupported parameter";
    let parts = spec.strip_suffix(')').and_then(|s| s.split_once('('));
    let (class, inner) = parts.ok_or(invalid)?;
    let types = constructor_types(inner).filter(|_| !class.is_empty() && !inner.contains(','));
    let types = types.ok_or(invalid)?.join(",");
    let built = Cases::plan_naming(&types, ints, longs, lengths, decimals, names)?;
    let mut values = built
        .rows
        .into_iter()
        .map(|row| json!({"object":class,"arguments":row}))
        .collect::<Vec<_>>();
    values.insert(1.min(values.len()), Value::Null);
    Ok((values, built.truncated))
}

/// The places in these rows that hold a built object: the positions leading to it.
pub fn object_places<'a>(rows: impl IntoIterator<Item = &'a Vec<Value>>) -> BTreeSet<Vec<usize>> {
    fn add(value: &Value, at: &mut Vec<usize>, found: &mut BTreeSet<Vec<usize>>) {
        // Every value of a list counts as one place.
        for element in value["list"].as_array().into_iter().flatten() {
            at.push(usize::MAX);
            add(element, at, found);
            at.pop();
        }
        if value.get("object").is_none() {
            return;
        }
        found.insert(at.clone());
        for (i, argument) in value["arguments"]
            .as_array()
            .into_iter()
            .flatten()
            .enumerate()
        {
            at.push(i);
            add(argument, at, found);
            at.pop();
        }
    }
    let mut found = BTreeSet::new();
    for row in rows {
        for (i, value) in row.iter().enumerate() {
            add(value, &mut vec![i], &mut found);
        }
    }
    found
}

/// How many objects deep an input may be.
const DEPTH: usize = 3;

/// What an object's constructor takes: the types between the `;` that are not inside another
/// object's brackets. None when the brackets do not match or nest too deep.
pub(crate) fn constructor_types(inner: &str) -> Option<Vec<&str>> {
    let mut types = Vec::new();
    let (mut depth, mut start) = (0usize, 0);
    for (i, c) in inner.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => depth = depth.checked_sub(1)?,
            ';' if depth == 0 => {
                types.push(&inner[start..i]);
                start = i + 1;
            }
            _ => {}
        }
        if depth >= DEPTH {
            return None;
        }
    }
    if !inner.is_empty() {
        types.push(&inner[start..]);
    }
    (depth == 0).then_some(types)
}

/// The inputs for a list or set, from `class<type;of;its;values>` , and whether some were left out,
/// which is always so: none, one value, the same one twice, two and three, and lengths around the
/// numbers in the code. A list itself may be null, but nothing in it is.
fn lists(
    spec: &str,
    ints: &[i64],
    longs: &[i64],
    lengths: &[i64],
    decimals: &[f64],
    names: &[String],
) -> Result<Vec<Value>> {
    let invalid = "unsupported parameter";
    let element = spec.strip_suffix('>').and_then(|s| s.split_once('<'));
    let element = element.ok_or(invalid)?.1;
    if element.contains(['<', '>']) {
        return Err(invalid.into());
    }
    let values = if element.contains('(') {
        objects(element, ints, longs, lengths, decimals, names)?.0
    } else {
        domain(element, ints, longs, lengths, decimals, names)?
    };
    let values: Vec<Value> = values.into_iter().filter(|v| !v.is_null()).collect();
    // Up to 24 of the values, spread over the whole range.
    let step = values.len().div_ceil(24).max(1);
    let some: Vec<Value> = values.into_iter().step_by(step).collect();
    let of = |picked: &[usize]| {
        let values = picked
            .iter()
            .filter_map(|&i| some.get(i % some.len().max(1)));
        json!({"list": values.cloned().collect::<Vec<_>>()})
    };
    let mut all = vec![of(&[]), Value::Null];
    all.extend((0..some.len()).map(|i| of(&[i])));
    for i in 0..some.len().min(6) {
        all.extend([of(&[i, i]), of(&[i, i + 1])]);
    }
    all.extend([of(&[0, 1, 2]), of(&[2, 1, 0])]);
    let counts = lengths.iter().filter(|&&n| (2..=8).contains(&n));
    for n in counts.flat_map(|&n| [n - 1, n, n + 1]) {
        all.push(of(&(0..n as usize).collect::<Vec<_>>()));
    }
    let mut seen = Vec::new();
    all.retain(|v| {
        !seen.contains(v) && {
            seen.push(v.clone());
            true
        }
    });
    Ok(all)
}

/// The parameter types of a method, without the constants of its enums or what builds its objects.
pub fn signature(spec: &str) -> String {
    spec.split(',')
        .map(|p| p.split(['=', '(', '<']).next().unwrap_or_default())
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

/// The values of one call as the helper reads them.
pub fn wire_row(values: &[Value]) -> String {
    let mut data = String::new();
    for (i, value) in values.iter().enumerate() {
        if i > 0 {
            data.push(',');
        }
        encode(&mut data, value, false);
    }
    data
}

/// One value as the helper reads it. `inside` says that it is part of another object.
fn encode(data: &mut String, value: &Value, inside: bool) {
    match value {
        Value::Null => data.push('~'),
        // "r", the number of an earlier call, and after "." a field of what it returned.
        Value::Object(earlier) if earlier.contains_key("from") => {
            data.push('r');
            data.push_str(&earlier["from"].to_string());
            if let Some(field) = earlier.get("field").and_then(Value::as_str) {
                data.push('.');
                data.push_str(field);
            }
        }
        Value::String(s) => {
            data.push('x');
            hex(data, s.bytes());
        }
        Value::Array(bytes) => {
            data.push('b');
            hex(data, signed(bytes));
        }
        // "l", then the values in brackets.
        Value::Object(list) if list.contains_key("list") => {
            data.push_str("l[");
            let values = list["list"].as_array().map(Vec::as_slice);
            for (i, value) in values.unwrap_or_default().iter().enumerate() {
                if i > 0 {
                    data.push(';');
                }
                encode(data, value, true);
            }
            data.push(']');
        }
        // "o" and the constructor's arguments. Inside another object it names its class too:
        // "n", the class, then the arguments in brackets.
        Value::Object(built) if built.contains_key("object") => {
            if inside {
                data.push('n');
                data.push_str(built["object"].as_str().unwrap_or_default());
                data.push('[');
            } else {
                data.push('o');
            }
            let arguments = built["arguments"].as_array().map(Vec::as_slice);
            for (i, argument) in arguments.unwrap_or_default().iter().enumerate() {
                if i > 0 {
                    data.push(';');
                }
                encode(data, argument, true);
            }
            if inside {
                data.push(']');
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
    /// A plan without names from any code.
    #[cfg(test)]
    pub fn plan(
        spec: &str,
        ints: &[i64],
        longs: &[i64],
        lengths: &[i64],
        decimals: &[f64],
    ) -> Result<Self> {
        Self::plan_naming(spec, ints, longs, lengths, decimals, &[])
    }

    /// Like `plan`, with names from the code that a text input can also be.
    pub fn plan_naming(
        spec: &str,
        ints: &[i64],
        longs: &[i64],
        lengths: &[i64],
        decimals: &[f64],
        names: &[String],
    ) -> Result<Self> {
        if spec.len() > 8192
            || spec
                .split(['=', ',', '|', '(', ';', ')', '<', '>'])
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
        // A constructor takes up to eight values, and so does the method called on it.
        if params.len() > 16 {
            return Err("unsupported arity".into());
        }
        let signature = signature(spec);
        // Whether an object has more inputs than were planned for it.
        let mut cut = false;
        let domains = params
            .iter()
            .map(|p| {
                // A list's brackets come before those of the objects in it.
                if p.find('<')
                    .is_some_and(|at| p.find('(').is_none_or(|object| at < object))
                {
                    cut = true;
                    return lists(p, ints, longs, lengths, decimals, names);
                }
                if !p.contains('(') {
                    return domain(p, ints, longs, lengths, decimals, names);
                }
                let (values, left_out) = objects(p, ints, longs, lengths, decimals, names)?;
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
            data.push_str(&wire_row(row));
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
        assert!(Cases::plan("demo.A(demo.B(int))", &[0], &[], &[], &[]).is_ok());
        let deep = "demo.A(demo.B(demo.C(demo.D(int))))";
        assert!(Cases::plan(deep, &[0], &[], &[], &[]).is_err());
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
    fn dates_and_amounts_are_written_as_java_writes_them() {
        assert_eq!(date(0), "1970-01-01");
        assert_eq!(date(BASE_DAY), "2026-01-15");
        assert_eq!(date(19_782), "2024-02-29");
        assert_eq!(date_time(BASE_DAY * 86_400), "2026-01-15T00:00");
        assert_eq!(date_time(-1), "1969-12-31T23:59:59");
        assert_eq!(instant(0), "1970-01-01T00:00:00Z");
        assert_eq!(instant(61), "1970-01-01T00:01:01Z");
        assert_eq!(hundredths(-5), "-0.05");
        assert_eq!(hundredths(50_000), "500");
        let days = dates(&[30]);
        assert_eq!(days[..2], [json!("2026-01-15"), Value::Null]);
        assert!(days.contains(&json!("2026-02-14")), "30 days on: {days:?}");
        let amounts = amounts(&[500], &[0.125]);
        for amount in ["0", "500", "499.99", "500.01", "0.125"] {
            assert!(amounts.contains(&json!(amount)), "{amount}");
        }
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
