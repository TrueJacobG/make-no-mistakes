//! Offline arithmetic over adjudicated 0A outcomes. No Git, model or network access.
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, Read};

fn blocked(reason: &str) -> Value {
    json!({"status":"inconclusive","reason":reason})
}

fn score(input: &Value) -> Value {
    let pins: Value = serde_json::from_str(include_str!("../benchmarks/0a/snapshots.json"))
        .expect("committed 0A pins");
    if input["protocol"] != pins["protocol"]
        || input["adjudication_locked"] != true
        || !input["model_revision"]
            .as_str()
            .is_some_and(|s| !s.trim().is_empty())
    {
        return blocked("missing protocol, model revision or locked adjudication");
    }
    let Some(cases) = input["cases"].as_array().filter(|v| v.len() == 20) else {
        return blocked("expected exactly 20 cases");
    };
    let mut ids = BTreeSet::new();
    let mut defects = BTreeMap::new();
    let mut controls = BTreeSet::new();
    let (mut intended, mut refactors) = (0, 0);
    let (mut additional, mut lost, mut suppressed) = (0, 0, 0);
    let (mut noisy, mut disputed, mut total) = (0usize, 0usize, 0usize);
    for case in cases {
        let Some(repo) = case["repository"].as_str() else {
            return blocked("missing repository");
        };
        let known = pins["repositories"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["repository"] == repo);
        let id = case["commit"].as_str().unwrap_or_default();
        if !known
            || id.len() != 40
            || !id
                .bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
            || !ids.insert(id)
        {
            return blocked("unknown repository, invalid or duplicate commit");
        }
        if !["A", "B", "C", "D"]
            .iter()
            .all(|arm| case["completed"][*arm] == true)
            || case["combined_seed"] != 42
            || case["eligibility_confirmed"] != true
        {
            return blocked("unmatched workflow, missing combined seed or unresolved eligibility");
        }
        match case["kind"].as_str() {
            Some("defect") => {
                let count = defects.entry(repo).or_insert(0);
                *count += 1;
                if *count > 5 || !matches!(case["severity"].as_str(), Some("high" | "critical")) {
                    return blocked("defect cap or severity violation");
                }
                let (Some(c), Some(d), Some(stable), Some(hidden)) = (
                    case["c_detected"].as_bool(),
                    case["d_detected"].as_bool(),
                    case["stable_matching_witness"].as_bool(),
                    case["suppressed"].as_bool(),
                ) else {
                    return blocked("missing or disputed defect outcome");
                };
                if d && hidden {
                    return blocked("conflicting detection and suppression");
                }
                additional += usize::from(!c && d && stable);
                lost += usize::from(c && !d);
                suppressed += usize::from(hidden);
            }
            Some("intended") => {
                intended += 1;
                controls.insert(repo);
            }
            Some("refactor") => {
                refactors += 1;
                controls.insert(repo);
            }
            _ => return blocked("unknown case kind"),
        }
        let Some(groups) = case["escalations"].as_array() else {
            return blocked("missing escalation accounting");
        };
        for group in groups {
            match group.as_str() {
                Some("useful") => {}
                Some("noise" | "duplicate" | "requested_change_misreported") => noisy += 1,
                Some("disputed") => disputed += 1,
                _ => return blocked("unknown escalation label"),
            }
            total += 1;
        }
    }
    if intended != 5 || refactors != 5 || !controls.iter().all(|r| defects.contains_key(r)) {
        return blocked("wrong control split or project");
    }
    let status = if total == 0
        || (additional >= 3 && noisy * 5 <= total && (noisy + disputed) * 5 > total)
    {
        "inconclusive"
    } else if additional < 3 || noisy * 5 > total {
        "thresholds_missed"
    } else {
        "thresholds_met"
    };
    json!({"status":status,"matched":20,"d_only_stable":additional,"c_only":lost,
        "suppressed":suppressed,"escalations":total,"noise_min":noisy,"noise_max":noisy+disputed})
}

fn main() {
    let mut bytes = Vec::new();
    let output = if io::stdin().take(1_000_001).read_to_end(&mut bytes).is_err()
        || bytes.len() > 1_000_000
    {
        blocked("input unavailable or larger than 1 MB")
    } else {
        serde_json::from_slice(&bytes)
            .map(|v| score(&v))
            .unwrap_or_else(|_| blocked("invalid JSON"))
    };
    println!("{output}");
    if output["status"] == "inconclusive" {
        std::process::exit(2)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> Value {
        let mut cases = Vec::new();
        for i in 0..20 {
            cases.push(json!({"repository":if i%2==0 {"spring-projects/spring-framework"}else{"gradle/gradle"},
                "commit":format!("{:040x}",i+1),"completed":{"A":true,"B":true,"C":true,"D":true},
                "eligibility_confirmed":true,"combined_seed":42,"kind":if i<10 {"defect"}else if i<15{"intended"}else{"refactor"},
                "severity":"high","c_detected":i==3,"d_detected":i<3,"stable_matching_witness":i<3,"suppressed":i==4,"escalations":[]}));
        }
        cases[0]["escalations"] = json!(["useful", "useful", "useful", "useful"]);
        cases[19]["escalations"] = json!(["duplicate"]);
        json!({"protocol":"0A v1","model_revision":"fixture","adjudication_locked":true,"cases":cases})
    }
    #[test]
    fn exact_boundary_and_stability() {
        let mut input = fixture();
        let result = score(&input);
        assert_eq!(result["status"], "thresholds_met");
        assert_eq!(result["c_only"], 1);
        assert_eq!(result["suppressed"], 1);
        input["cases"][0]["stable_matching_witness"] = json!(false);
        assert_eq!(score(&input)["status"], "thresholds_missed");
    }
    #[test]
    fn pooling_duplicates_and_uncertainty() {
        let mut input = fixture();
        for (groups, status) in [
            (json!(["useful", "useful", "useful"]), "thresholds_missed"),
            (
                json!(["useful", "useful", "useful", "disputed"]),
                "inconclusive",
            ),
            (
                json!(["useful", "requested_change_misreported"]),
                "thresholds_missed",
            ),
        ] {
            input["cases"][0]["escalations"] = groups;
            assert_eq!(score(&input)["status"], status);
        }
        input["cases"][0]["escalations"] = json!([]);
        input["cases"][19]["escalations"] = json!([]);
        assert_eq!(score(&input)["status"], "inconclusive");
    }
    #[test]
    fn broken_pairs_are_never_misses() {
        for pointer in [
            "/cases/1/completed/C",
            "/cases/0/c_detected",
            "/cases/1/kind",
            "/cases/1/eligibility_confirmed",
            "/model_revision",
        ] {
            let mut input = fixture();
            *input.pointer_mut(pointer).unwrap() = Value::Null;
            assert_eq!(score(&input)["status"], "inconclusive");
        }
        let mut input = fixture();
        input["cases"][1] = input["cases"][0].clone();
        assert_eq!(score(&input)["status"], "inconclusive");
    }
}
