use std::collections::BTreeSet;

pub fn generate(strategy: &str, literals: &[i64], int: bool) -> Vec<i64> {
    let mut inputs = BTreeSet::new();
    let (min, max) = if int {
        (i32::MIN as i64, i32::MAX as i64)
    } else {
        (i64::MIN, i64::MAX)
    };
    if matches!(strategy, "boundary" | "combined") {
        inputs.extend([min, min + 1, -1, 0, 1, max - 1, max]);
    }
    if matches!(strategy, "changed" | "combined") {
        for &n in literals {
            inputs.extend([n.saturating_sub(1), n, n.saturating_add(1)]);
        }
    }
    if matches!(strategy, "random" | "combined") {
        let mut state = 42u64;
        for _ in 0..64 {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            inputs.insert(if int {
                state as i32 as i64
            } else {
                state as i64
            });
        }
    }
    inputs
        .into_iter()
        .filter(|n| (min..=max).contains(n))
        .collect()
}

// Remove ordinary Java comments and quoted literals before collecting numeric hints.
// Preserve newlines so positional comparisons still line up.
pub fn code_only(src: &str) -> String {
    let bytes = src.as_bytes();
    let mut out = bytes.to_vec();
    let mut i = 0;
    while i < bytes.len() {
        let tail = &bytes[i..];
        let (open, close, quoted): (usize, &[u8], bool) = if tail.starts_with(b"//") {
            (2, b"\n", false)
        } else if tail.starts_with(b"/*") {
            (2, b"*/", false)
        } else if tail.starts_with(b"\"\"\"") {
            (3, b"\"\"\"", true)
        } else if tail[0] == b'"' || tail[0] == b'\'' {
            (1, &tail[..1], true)
        } else {
            i += 1;
            continue;
        };
        let start = i;
        i += open;
        while i < bytes.len() {
            if bytes[i..].starts_with(close) {
                i += close.len();
                break;
            }
            if quoted && bytes[i] == b'\\' && i + 1 < bytes.len() {
                i += 1
            }
            i += 1;
        }
        for ch in &mut out[start..i] {
            if *ch != b'\n' {
                *ch = b' '
            }
        }
    }
    String::from_utf8(out).expect("only complete literal or comment spans were removed")
}

pub fn numbers(s: &str) -> Vec<i64> {
    let src = code_only(s);
    let mut out = Vec::new();
    for (i, _) in src.match_indices(|c: char| c.is_ascii_digit()) {
        let prev = src[..i].chars().next_back();
        if prev.is_some_and(|c| c.is_alphanumeric() || matches!(c, '_' | '$' | '.')) {
            continue;
        }
        let part = &src[i..];
        if let Some(hex) = part.strip_prefix("0x").or_else(|| part.strip_prefix("0X")) {
            let len = hex
                .find(|c: char| !c.is_ascii_hexdigit() && c != '_')
                .unwrap_or(hex.len());
            let suffix = hex[len..].chars().next();
            let long = matches!(suffix, Some('l' | 'L'));
            if (long || !suffix.is_some_and(char::is_alphanumeric))
                && let Ok(bits) = u64::from_str_radix(&hex[..len].replace('_', ""), 16)
            {
                let negated = prev == Some('-');
                // As in Java, a literal without `L` that fills 32 bits is a negative `int`.
                out.push(match u32::try_from(bits) {
                    Ok(bits) if !long => {
                        let value = bits as i32;
                        i64::from(if negated { value.wrapping_neg() } else { value })
                    }
                    _ if negated => (bits as i64).wrapping_neg(),
                    _ => bits as i64,
                });
            }
            continue;
        }
        let len = part
            .find(|c: char| !c.is_ascii_digit() && c != '_')
            .unwrap_or(part.len());
        let suffix = part[len..].chars().next();
        if suffix
            .is_some_and(|c| c.is_alphanumeric() && !matches!(c, 'd' | 'D' | 'l' | 'L' | 'f' | 'F'))
        {
            continue;
        }
        let start = if prev == Some('-') { i - 1 } else { i };
        if let Ok(value) = src[start..i + len].replace('_', "").parse() {
            out.push(value)
        }
    }
    out
}
/// Decimal literals such as `0.25` or `1e-3`, which `numbers` reads only in part.
pub fn decimals(s: &str) -> Vec<f64> {
    let src = code_only(s);
    let mut out = Vec::new();
    for (i, _) in src.match_indices(|c: char| c.is_ascii_digit()) {
        let prev = src[..i].chars().next_back();
        if prev.is_some_and(|c| c.is_alphanumeric() || matches!(c, '_' | '$' | '.')) {
            continue;
        }
        let part = &src[i..];
        let len = part
            .char_indices()
            .find(|&(k, c)| {
                let exponent_sign = matches!(c, '+' | '-') && part[..k].ends_with(['e', 'E']);
                !(c.is_ascii_digit() || matches!(c, '_' | '.' | 'e' | 'E') || exponent_sign)
            })
            .map_or(part.len(), |(k, _)| k);
        let token = &part[..len];
        if token.contains(['.', 'e', 'E'])
            && let Ok(value) = token.replace('_', "").parse::<f64>()
        {
            out.push(if prev == Some('-') { -value } else { value });
        }
    }
    out
}

/// The names of the enum constants a file declares. A code a user types, such as `SPRING10`, is
/// often one of them. Text literals are not read: they can hold secrets.
pub fn constants(src: &str) -> Vec<String> {
    let mut parser = tree_sitter::Parser::new();
    let tree = parser
        .set_language(&tree_sitter_java::LANGUAGE.into())
        .ok()
        .and_then(|()| parser.parse(src, None));
    let mut found = Vec::new();
    let mut nodes = tree.iter().map(|tree| tree.root_node()).collect::<Vec<_>>();
    while let Some(node) = nodes.pop() {
        if node.kind() == "enum_constant"
            && let Some(name) = node.child_by_field_name("name")
            && let Some(name) = src.get(name.byte_range())
        {
            found.push(name.to_owned());
        }
        nodes.extend((0..node.child_count()).filter_map(|i| node.child(i as _)));
    }
    found
}

#[test]
fn reads_the_names_of_enum_constants_and_no_text() {
    let source = r#"class A { String key = "sk_live"; enum Code { SPRING10 { int f() { return 1; } }, SAVE5 } }"#;
    let mut found = constants(source);
    found.sort();
    assert_eq!(found, ["SAVE5", "SPRING10"]);
}

/// The amounts in `new BigDecimal("…")`. They are written as text, which `code_only` removes.
pub fn amounts(s: &str) -> impl Iterator<Item = f64> {
    s.split("BigDecimal(\"")
        .skip(1)
        .filter_map(|rest| rest.split_once('"')?.0.parse().ok())
        .filter(|n: &f64| n.is_finite())
}

#[test]
fn reads_amounts_written_as_text() {
    let source =
        r#"a(new BigDecimal("500"), new java.math.BigDecimal("-0.5"), "7", BigDecimal.ONE)"#;
    assert_eq!(amounts(source).collect::<Vec<_>>(), [500.0, -0.5]);
}

#[test]
fn reads_hex_literals() {
    assert_eq!(
        numbers("b == 0x42 || b == (byte) 0XaaL || n > -0x1_0 || v0x5 == 0xg"),
        [66, 170, -16]
    );
}

#[test]
fn hex_int_literals_keep_their_java_sign() {
    assert_eq!(
        numbers("a == 0xCAFEBABE || b == 0x80000000 || c == 0xFFFFFFFFL || d == -0x80000000"),
        [-889275714, -2147483648, 4294967295, -2147483648]
    );
}

#[test]
fn reads_decimal_literals() {
    assert_eq!(
        decimals("x > 0.25 && y < -1_000.5f || z == 1e-3; a[0x1e] = 7; v2.5 /* 9.5 */"),
        [0.25, -1000.5, 0.001]
    );
}

#[test]
fn signed_edges() {
    assert_eq!(numbers("n >= -1_000L && n < 1024d"), [-1000, 1024]);
    assert_eq!(
        generate("changed", &[i64::MAX], false),
        [i64::MAX - 1, i64::MAX]
    );
    assert_eq!(
        generate("changed", &[i32::MIN as i64], true),
        [i32::MIN as i64, i32::MIN as i64 + 1]
    );
}

#[test]
fn ignores_text_and_identifier_numbers() {
    assert_eq!(
        numbers("/* 77 */ if (value2 < 1_024L) return \"49\"; // 33"),
        [1024]
    );
}
