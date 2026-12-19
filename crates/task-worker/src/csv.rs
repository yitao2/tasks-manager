//! 安全、受限的 RFC 4180 CSV 编码。

use std::fmt;

/// 单次同步 CSV 导出的最大明细行数。
pub const MAX_EXPORT_ROWS: usize = 5_000;
/// 单次同步 CSV 导出文件的最大字节数（包含 UTF-8 BOM）。
pub const MAX_EXPORT_BYTES: usize = 10 * 1024 * 1024;

/// CSV 单元格值；只有文本字段执行公式注入防护。
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CsvValue {
    /// 来自用户或数据库的文本。
    Text(String),
    /// 由服务端生成的可信数字文本。
    Number(String),
    /// 由服务端生成的布尔值。
    Boolean(bool),
    /// 空单元格或 SQL NULL。
    Empty,
}

/// CSV 编码失败原因。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CsvError {
    /// 明细行数超过单次同步导出上限。
    TooManyRows,
    /// 编码后的 CSV 超过字节上限。
    TooLarge,
    /// 数据行字段数量与固定表头不一致。
    ColumnCountMismatch,
}

impl fmt::Display for CsvError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooManyRows => formatter.write_str("CSV 明细行数超过上限"),
            Self::TooLarge => formatter.write_str("CSV 文件大小超过上限"),
            Self::ColumnCountMismatch => formatter.write_str("CSV 数据列数与表头不一致"),
        }
    }
}

impl std::error::Error for CsvError {}

/// 将固定表头和数据行编码为 UTF-8 BOM、CRLF 结尾的 CSV。
///
/// 文本字段独立执行公式注入防护和 RFC 4180 引号转义；数字与布尔值
/// 保持可信的服务端格式，不会将合法负数误判为公式。
pub fn encode_csv(headers: &[&str], rows: &[Vec<CsvValue>]) -> Result<Vec<u8>, CsvError> {
    if rows.len() > MAX_EXPORT_ROWS {
        return Err(CsvError::TooManyRows);
    }

    let mut output = String::with_capacity(4 * 1024);
    output.push('\u{FEFF}');

    let header = headers
        .iter()
        .map(|value| CsvValue::Text((*value).to_owned()))
        .collect::<Vec<_>>();
    append_row(&mut output, &header)?;

    for row in rows {
        if row.len() != headers.len() {
            return Err(CsvError::ColumnCountMismatch);
        }
        append_row(&mut output, row)?;
    }

    Ok(output.into_bytes())
}

fn append_row(output: &mut String, row: &[CsvValue]) -> Result<(), CsvError> {
    for (index, value) in row.iter().enumerate() {
        if index > 0 {
            output.push(',');
        }
        let encoded_length = encoded_field_length(value);
        if output
            .len()
            .checked_add(encoded_length)
            .and_then(|length| length.checked_add(2))
            .is_none_or(|length| length > MAX_EXPORT_BYTES)
        {
            return Err(CsvError::TooLarge);
        }
        append_field(output, value);
    }
    output.push_str("\r\n");
    if output.len() > MAX_EXPORT_BYTES {
        return Err(CsvError::TooLarge);
    }
    Ok(())
}

fn encoded_field_length(value: &CsvValue) -> usize {
    let (text, formula_prefix) = match value {
        CsvValue::Text(text) => (text.as_str(), needs_formula_prefix(text)),
        CsvValue::Number(text) => (text.as_str(), false),
        CsvValue::Boolean(true) => return 4,
        CsvValue::Boolean(false) => return 5,
        CsvValue::Empty => return 0,
    };

    let mut length = text.len() + if formula_prefix { 1 } else { 0 };
    let mut needs_quotes = false;
    for byte in text.bytes() {
        match byte {
            b'"' => {
                length += 1;
                needs_quotes = true;
            }
            b',' | b'\r' | b'\n' => needs_quotes = true,
            _ => {}
        }
    }
    if needs_quotes {
        length += 2;
    }
    length
}

fn append_field(output: &mut String, value: &CsvValue) {
    match value {
        CsvValue::Text(text) => append_text(output, text, true),
        CsvValue::Number(number) => append_text(output, number, false),
        CsvValue::Boolean(value) => output.push_str(if *value { "true" } else { "false" }),
        CsvValue::Empty => {}
    }
}

fn append_text(output: &mut String, text: &str, protect_formula: bool) {
    let quote = text
        .chars()
        .any(|character| matches!(character, ',' | '"' | '\r' | '\n'));
    if quote {
        output.push('"');
    }
    if protect_formula && needs_formula_prefix(text) {
        output.push('\'');
    }
    for character in text.chars() {
        if character == '"' {
            output.push_str("\"\"");
        } else {
            output.push(character);
        }
    }
    if quote {
        output.push('"');
    }
}

fn needs_formula_prefix(text: &str) -> bool {
    text.bytes()
        .find(|byte| !byte.is_ascii_whitespace() && !byte.is_ascii_control())
        .is_some_and(|byte| matches!(byte, b'=' | b'+' | b'-' | b'@'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_utf8_bom_crlf_and_rfc4180_quoted_fields() {
        let bytes = encode_csv(
            &["name", "description", "count"],
            &[vec![
                CsvValue::Text("中文,团队".to_owned()),
                CsvValue::Text("他说：\"完成\"\r\n第二行".to_owned()),
                CsvValue::Number("12".to_owned()),
            ]],
        )
        .unwrap();
        let text = String::from_utf8(bytes).unwrap();
        assert!(text.starts_with('\u{FEFF}'));
        assert!(text.contains("\"中文,团队\""));
        assert!(text.contains("\"他说：\"\"完成\"\"\r\n第二行\""));
        assert!(text.ends_with("\r\n"));
    }

    #[test]
    fn neutralizes_formula_like_text_after_ascii_whitespace_and_controls() {
        let payloads = [
            "=1+1",
            "+cmd",
            "-cmd",
            "@SUM(A1:A2)",
            "  =1+1",
            "\t+cmd",
            "\r@SUM(A1:A2)",
            "\n-cmd",
        ];
        for payload in payloads {
            let text = String::from_utf8(
                encode_csv(&["value"], &[vec![CsvValue::Text(payload.to_owned())]]).unwrap(),
            )
            .unwrap();
            assert!(text.starts_with("\u{FEFF}value\r\n"));
            assert!(
                text.contains(&format!("'{payload}")),
                "payload was not neutralized: {payload:?}"
            );
        }
    }

    #[test]
    fn trusted_negative_numbers_are_not_formula_neutralized() {
        let text = String::from_utf8(
            encode_csv(
                &["count", "ratio"],
                &[vec![
                    CsvValue::Number("-12".to_owned()),
                    CsvValue::Number("-0.25".to_owned()),
                ]],
            )
            .unwrap(),
        )
        .unwrap();
        assert!(text.contains("\r\n-12,-0.25\r\n"));
    }

    #[test]
    fn rejects_mismatched_columns_and_over_limit_rows() {
        assert_eq!(
            encode_csv(&["a", "b"], &[vec![CsvValue::Text("only one".to_owned())]]),
            Err(CsvError::ColumnCountMismatch)
        );
        let rows = (0..=MAX_EXPORT_ROWS)
            .map(|_| vec![CsvValue::Text("x".to_owned())])
            .collect::<Vec<_>>();
        assert_eq!(encode_csv(&["value"], &rows), Err(CsvError::TooManyRows));
    }

    #[test]
    fn rejects_oversized_output_without_truncating_utf8() {
        let large = "中".repeat(MAX_EXPORT_BYTES / 2);
        assert_eq!(
            encode_csv(&["value"], &[vec![CsvValue::Text(large)]]),
            Err(CsvError::TooLarge)
        );
    }

    #[test]
    fn serializes_null_as_empty_cell_and_preserves_field_order() {
        let text = String::from_utf8(
            encode_csv(
                &["first", "second", "third"],
                &[vec![
                    CsvValue::Text("A".to_owned()),
                    CsvValue::Empty,
                    CsvValue::Boolean(false),
                ]],
            )
            .unwrap(),
        )
        .unwrap();
        assert!(text.ends_with("A,,false\r\n"));
    }
}
