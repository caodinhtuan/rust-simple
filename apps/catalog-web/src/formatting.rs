//! Read-only display formatting. Never use formatted values in API payloads or inputs.

use serde_json::Value;

pub const EMPTY: &str = "—";

/// Locale comes from I18n; API timestamps display in the catalog's business timezone.
pub struct DisplayFormat<'a> {
    locale: &'a str,
}

impl<'a> DisplayFormat<'a> {
    pub fn new(locale: &'a str) -> Self {
        Self { locale }
    }

    /// Uses decimal text/BigInt in the browser, preserving the full i64 range.
    pub fn integer(&self, value: i64) -> String {
        self.numeric(&value.to_string(), "integer")
    }

    /// Finite decimal numbers display with at most three fractional digits.
    pub fn number(&self, value: f64) -> String {
        if !value.is_finite() {
            return EMPTY.to_owned();
        }
        self.numeric(&value.to_string(), "number")
    }

    pub fn vnd(&self, value: i64) -> String {
        self.numeric(&value.to_string(), "vnd")
    }

    /// A ratio, e.g. 0.125 -> 12.5% in English, with at most one decimal digit.
    pub fn percent(&self, ratio: f64) -> String {
        if !ratio.is_finite() {
            return EMPTY.to_owned();
        }
        self.numeric(&ratio.to_string(), "percent")
    }

    /// RFC3339 instants only; ambiguous timestamps without an offset are rejected.
    pub fn datetime(&self, value: &str) -> String {
        self.temporal(value, "datetime")
    }

    /// Calendar dates (YYYY-MM-DD) are formatted without timezone conversion.
    pub fn date(&self, value: &str) -> String {
        self.temporal(value, "date")
    }

    /// Shared field policy for generic CRUD tables/details; identifiers remain raw.
    pub fn cell(&self, column: &str, value: &Value) -> String {
        if value.is_null()
            || value.as_str().is_some_and(|s| s.trim().is_empty())
        {
            return EMPTY.to_owned();
        }
        if column == "id" || column.ends_with("_id") {
            return plain(value);
        }
        if let Some(value) = value.as_i64().filter(|_| column.ends_with("_vnd"))
        {
            return self.vnd(value);
        }
        if let Some(text) = value.as_str() {
            if column.ends_with("_at") {
                return self.datetime(text);
            }
            if column.ends_with("_date") {
                return self.date(text);
            }
        }
        if let Some(number) = value.as_number() {
            if number.is_f64() {
                return self.number(number.as_f64().unwrap_or(f64::NAN));
            }
            // Preserve unsigned integers too, without routing through f64.
            return self.numeric(&number.to_string(), "integer");
        }
        plain(value)
    }

    fn numeric(&self, value: &str, kind: &str) -> String {
        #[cfg(target_arch = "wasm32")]
        {
            browser_number(self.locale, value, kind)
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            fallback_number(self.locale, value, kind)
        }
    }

    fn temporal(&self, value: &str, kind: &str) -> String {
        #[cfg(target_arch = "wasm32")]
        {
            browser_date(self.locale, value, kind)
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = (value, kind);
            EMPTY.to_owned()
        }
    }
}

fn plain(value: &Value) -> String {
    value
        .as_str()
        .map(str::to_owned)
        .unwrap_or_else(|| value.to_string())
}

// Host fallback allows pure field-policy tests without invoking browser APIs.
#[cfg(not(target_arch = "wasm32"))]
fn fallback_number(locale: &str, value: &str, kind: &str) -> String {
    if kind == "percent" {
        return format!(
            "{}%",
            fallback_number(
                locale,
                &(value.parse::<f64>().unwrap_or_default() * 100.0).to_string(),
                "number"
            )
        );
    }
    let vi = locale == "vi" || locale.starts_with("vi-");
    let separator = if vi { '.' } else { ',' };
    let (integer, fraction) = value.split_once('.').unwrap_or((value, ""));
    let (sign, digits) = integer
        .strip_prefix('-')
        .map_or(("", integer), |digits| ("-", digits));
    let mut out = String::from(sign);
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            out.push(separator);
        }
        out.push(digit);
    }
    if !fraction.is_empty() {
        out.push(if vi { ',' } else { '.' });
        out.push_str(fraction);
    }
    if kind == "vnd" {
        out.push_str(" VND");
    }
    out
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen(inline_js = r#"
const formats = new Map();
function cached(locale, kind, options, date = false) {
  const key = `${locale}:${kind}`;
  if (!formats.has(key)) {
    if (formats.size >= 64) formats.clear();
    formats.set(key, date ? new Intl.DateTimeFormat(locale, options) : new Intl.NumberFormat(locale, options));
  }
  return formats.get(key);
}
export function browser_number(locale, value, kind) {
  try {
    const options = kind === 'vnd' ? {style:'currency',currency:'VND',currencyDisplay:'code',maximumFractionDigits:0}
      : kind === 'percent' ? {style:'percent',maximumFractionDigits:1}
      : {maximumFractionDigits:kind === 'integer' ? 0 : 3};
    const number = kind === 'integer' || kind === 'vnd' ? BigInt(value) : Number(value);
    if (typeof number === 'number' && !Number.isFinite(number)) return '—';
    return cached(locale, kind, options).format(number);
  } catch { return '—'; }
}
export function browser_date(locale, value, kind) {
  try {
    const calendar = kind === 'date';
    if (calendar ? !/^\d{4}-\d{2}-\d{2}$/.test(value)
      : !/^\d{4}-\d{2}-\d{2}T(?:[01]\d|2[0-3]):[0-5]\d:[0-5]\d(\.\d+)?(Z|[+-](?:[01]\d|2[0-3]):[0-5]\d)$/
        .test(value)) return '—';
    // Reject invalid calendar dates instead of JavaScript's silent rollover.
    const day = new Date(value.slice(0,10) + 'T00:00:00Z');
    if (!Number.isFinite(day.getTime()) || day.toISOString().slice(0,10) !== value.slice(0,10)) return '—';
    const date = calendar ? day : new Date(value);
    if (!Number.isFinite(date.getTime())) return '—';
    const options = calendar ? {year:'numeric',month:'2-digit',day:'2-digit',timeZone:'UTC'}
      : {year:'numeric',month:'2-digit',day:'2-digit',
         hour:'2-digit',minute:'2-digit',second:'2-digit',hourCycle:'h23',timeZone:'Asia/Ho_Chi_Minh'};
    return cached(locale, kind, options, true).format(date);
  } catch { return '—'; }
}
"#)]
extern "C" {
    fn browser_number(locale: &str, value: &str, kind: &str) -> String;
    fn browser_date(locale: &str, value: &str, kind: &str) -> String;
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn preserves_integer_precision_and_localizes_grouping() {
        assert_eq!(
            DisplayFormat::new("en").integer(i64::MIN),
            "-9,223,372,036,854,775,808"
        );
        assert_eq!(DisplayFormat::new("vi").integer(1234567), "1.234.567");
        assert_eq!(DisplayFormat::new("vi").number(-1234.5), "-1.234,5");
        assert_eq!(DisplayFormat::new("en").number(f64::NAN), EMPTY);
    }

    #[test]
    fn distinguishes_identifiers_money_empty_and_business_strings() {
        let f = DisplayFormat::new("en");
        assert_eq!(f.cell("product_id", &json!(1234)), "1234");
        assert_eq!(f.cell("phone", &json!("001234")), "001234");
        assert_eq!(f.cell("unit_price_vnd", &json!(1234000)), "1,234,000 VND");
        assert_eq!(f.cell("quantity", &json!(null)), EMPTY);
        assert_eq!(f.cell("name", &json!("  ")), EMPTY);
        assert_eq!(
            f.cell("quantity", &json!(u64::MAX)),
            "18,446,744,073,709,551,615"
        );
        assert_eq!(f.percent(0.125), "12.5%");
    }
}
