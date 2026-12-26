//! Assertions run against the received response, once, before entering history.
use crate::http::{Reply, expand};
use serde_json::Value;
use zerda_model::{Check, CheckKind, Field};

/// 单条响应断言的结果，顺序与草稿中的断言一致。
pub struct Outcome {
    /// 使用原始表达式，不展开预期值中的环境变量。
    pub label: String,
    /// 失败原因；通过时为 `None`。
    pub failure: Option<String>,
}

pub(crate) fn evaluate(checks: &[Check], vars: &[Field], reply: &Reply) -> Vec<Outcome> {
    let json = std::cell::OnceCell::new();
    checks
        .iter()
        .map(|check| {
            let key = check.key.trim();
            let label = match check.kind {
                CheckKind::Status => "状态码".into(),
                CheckKind::MaxTime => "耗时上限 (ms)".into(),
                CheckKind::Contains => "正文包含".into(),
                CheckKind::Header => format!("响应头 {key} 包含"),
                CheckKind::Json => format!("JSON {key} 等于"),
            };
            let failure = verify(check, vars, reply, &json).err();
            Outcome {
                label: format!("{label} · {}", check.expected),
                failure,
            }
        })
        .collect()
}

fn verify(
    check: &Check,
    vars: &[Field],
    reply: &Reply,
    json: &std::cell::OnceCell<Result<Value, serde_json::Error>>,
) -> Result<(), String> {
    let expected = expand(&check.expected, vars)?;
    if expected.is_empty() {
        return Err("请填写预期值".into());
    }
    let key = check.key.trim();
    match check.kind {
        CheckKind::Status => {
            let code = http::StatusCode::from_bytes(expected.trim().as_bytes())
                .map_err(|_| "请填写三位状态码")?;
            if reply.status != code {
                return Err(format!("实际为 {}", reply.status));
            }
        }
        CheckKind::MaxTime => {
            let limit = expected.trim().parse::<u64>().map_err(|_| "请填写毫秒数")?;
            if reply.elapsed > std::time::Duration::from_millis(limit) {
                return Err(format!(
                    "实际耗时 {:.2} ms",
                    reply.elapsed.as_secs_f64() * 1000.
                ));
            }
        }
        CheckKind::Header => {
            if key.is_empty() {
                return Err("请填写响应头名称".into());
            }
            if !reply
                .headers
                .lines()
                .filter_map(|s| s.split_once(':'))
                .any(|(k, v)| k.eq_ignore_ascii_case(key) && v.trim().contains(expected.as_ref()))
            {
                return Err("未找到匹配的响应头".into());
            }
        }
        CheckKind::Contains | CheckKind::Json if reply.truncated || reply.binary.is_some() => {
            return Err("需要完整的 UTF-8 响应正文".into());
        }
        CheckKind::Contains => {
            if !reply.text.contains(expected.as_ref()) {
                return Err("未找到指定文本".into());
            }
        }
        CheckKind::Json => {
            if !key.is_empty() && !key.starts_with('/') {
                return Err("JSON Pointer 必须以 / 开头".into());
            }
            let root = json
                .get_or_init(|| serde_json::from_str(&reply.text))
                .as_ref()
                .map_err(|_| "响应不是有效的 JSON")?;
            let actual = root.pointer(key).ok_or("路径不存在")?;
            let value = serde_json::from_str::<Value>(&expected)
                .unwrap_or_else(|_| Value::String(expected.into_owned()));
            if actual != &value {
                return Err("实际值或类型与预期不符".into());
            }
        }
    }
    Ok(())
}
