//! Environment variable parsing, expansion, and configuration file utilities.

// Project rule 16 forbids `?`, and this lint asks for exactly that rewrite.
#![allow(clippy::question_mark)]

use anyhow::{anyhow, Result};
use std::collections::HashMap;
use std::fs;
use std::path::Path;

use super::procfile::ENVVAR_RE;

/// Expand shell-style environment variables ($VAR and ${VAR}) in a buffer.
/// If var not found and no default, keep original text. If default given, use it.
pub fn expandvars(buffer: &str, env: &HashMap<String, String>, default: Option<&str>) -> String {
    ENVVAR_RE
        .replace_all(buffer, |caps: &regex::Captures| {
            // Group 2 is the braced name (${VAR}), group 1 is $VAR (word chars)
            let var_name = caps
                .get(2)
                .map(|m| m.as_str())
                .unwrap_or_else(|| caps.get(1).unwrap().as_str());

            if let Some(val) = env.get(var_name) {
                val.clone()
            } else {
                match default {
                    Some(d) => d.to_string(),
                    None => caps.get(0).unwrap().as_str().to_string(),
                }
            }
        })
        .to_string()
}

/// One line of an ENV file.
pub(crate) enum SettingLine<'a> {
    /// A blank line or a comment.
    Skip,
    /// `key=value`, the key trimmed and without an `export ` prefix, the
    /// value as written.
    Assign { key: &'a str, value: &'a str },
    /// A line with no `=`.
    Malformed,
}

impl<'a> SettingLine<'a> {
    pub(crate) fn read(line: &'a str) -> SettingLine<'a> {
        let start = line.trim_start();
        if start.is_empty() || start.starts_with('#') {
            return SettingLine::Skip;
        }
        match line.split_once('=') {
            Some((key, value)) => SettingLine::Assign {
                key: without_export(key.trim()),
                value,
            },
            None => SettingLine::Malformed,
        }
    }
}

/// The key and raw value of an ENV line, read as [`parse_settings`] reads
/// it: `None` for a blank line, a comment or a line without `=`. Code that
/// scans ENV lines itself uses this, so `export KEY=...` is seen as `KEY`.
pub fn assignment(line: &str) -> Option<(&str, &str)> {
    match SettingLine::read(line) {
        SettingLine::Assign { key, value } => Some((key, value)),
        SettingLine::Skip | SettingLine::Malformed => None,
    }
}

fn without_export(key: &str) -> &str {
    match key.strip_prefix("export") {
        Some(rest) if rest.starts_with(char::is_whitespace) => rest.trim_start(),
        _ => key,
    }
}

/// A trimmed ENV value with one pair of matching outer quotes taken off.
enum Value<'a> {
    /// Single quoted: taken as is.
    Literal(&'a str),
    /// Double quoted or bare: `$VAR` references are expanded.
    Expanded(&'a str),
}

impl<'a> From<&'a str> for Value<'a> {
    fn from(value: &'a str) -> Value<'a> {
        let quoted = |quote: char| {
            value
                .strip_prefix(quote)
                .and_then(|rest| rest.strip_suffix(quote))
        };
        if let Some(inner) = quoted('\'') {
            return Value::Literal(inner);
        }
        Value::Expanded(quoted('"').unwrap_or(value))
    }
}

/// `text` without NUL and other control characters, tabs kept.
fn without_control_chars(text: &str) -> String {
    text.chars()
        .filter(|c| !c.is_control() || *c == '\t')
        .collect()
}

fn read_settings_file(filename: &Path) -> Result<String> {
    match fs::read_to_string(filename) {
        Ok(content) => Ok(content),
        Err(e) => Err(anyhow!("failed to read {}: {e}", filename.display())),
    }
}

/// The key and raw value of every assignment in `content`, in order.
fn assignments<'a>(filename: &Path, content: &'a str) -> Result<Vec<(&'a str, &'a str)>> {
    let mut found = Vec::new();
    for (index, line) in content.lines().enumerate() {
        match SettingLine::read(line) {
            SettingLine::Skip => {}
            SettingLine::Assign { key, value } => found.push((key, value)),
            SettingLine::Malformed => {
                return Err(anyhow!(
                    "{}:{}: malformed setting, expected KEY=VALUE",
                    filename.display(),
                    index + 1
                ))
            }
        }
    }
    Ok(found)
}

/// Parse KEY=VALUE file with variable interpolation into `env`, skipping
/// comments and blank lines, and return the merged map.
///
/// The basics of dotenv apply: an `export ` before the key is dropped, a
/// line whose first non blank character is `#` is a comment, and one pair
/// of matching outer quotes is taken off the trimmed value. A single quoted
/// value is literal; a bare or double quoted one expands `$VAR` and
/// `${VAR}`. There are no escape sequences.
///
/// A line without `=` fails the whole file: `env` is left as it was and the
/// error names the file and line but not the line itself, which may hold a
/// secret. Acting on part of an ENV file would run the app with settings its
/// owner did not write. A missing file adds nothing.
pub fn parse_settings(
    filename: &Path,
    env: &mut HashMap<String, String>,
) -> Result<HashMap<String, String>> {
    if !filename.exists() {
        return Ok(HashMap::new());
    }

    let content = match read_settings_file(filename) {
        Ok(content) => content,
        Err(e) => return Err(e),
    };
    let lines = match assignments(filename, &content) {
        Ok(lines) => lines,
        Err(e) => return Err(e),
    };
    let mut merged = env.clone();
    for (key, raw) in lines {
        let resolved = match Value::from(raw.trim()) {
            Value::Literal(text) => without_control_chars(text),
            Value::Expanded(text) => expandvars(&without_control_chars(text), &merged, None),
        };
        merged.insert(key.to_string(), resolved);
    }

    *env = merged.clone();
    Ok(merged)
}

/// Read a KEY=VALUE file riku wrote with values already resolved, such as
/// `LIVE_ENV`: each value is taken exactly as it follows the `=`, with no
/// unquoting or `$VAR` expansion, since expanding it again would change a
/// `$` the app's value holds. Comments, blank lines and `export ` are
/// handled as in [`parse_settings`], and so is a line without `=`. A
/// missing file is an empty map.
pub fn parse_resolved_settings(filename: &Path) -> Result<HashMap<String, String>> {
    if !filename.exists() {
        return Ok(HashMap::new());
    }
    let content = match read_settings_file(filename) {
        Ok(content) => content,
        Err(e) => return Err(e),
    };
    match assignments(filename, &content) {
        Ok(lines) => Ok(lines
            .into_iter()
            .map(|(key, value)| (key.to_string(), value.to_string()))
            .collect()),
        Err(e) => Err(e),
    }
}

/// Write key=value config file atomically (temp file + fsync + rename), so a
/// crash mid-write never leaves a truncated ENV file for the next reader.
///
/// An ENV file holds the app's secrets, so the file is `0600`. Callers
/// create its directory with [`super::fs::create_private_dir`].
pub fn write_config(filename: &Path, bag: &HashMap<String, String>, separator: &str) -> Result<()> {
    let mut content = String::new();
    for (k, v) in bag.iter() {
        content.push_str(&format!("{}{}{}\n", k, separator, v));
    }
    super::fs::write_private(filename, content.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write as IoWrite;
    use tempfile::NamedTempFile;

    #[test]
    fn test_expandvars_simple() {
        let mut env = HashMap::new();
        env.insert("HOME".into(), "/home/user".into());
        assert_eq!(expandvars("$HOME/bin", &env, None), "/home/user/bin");
    }

    #[test]
    fn test_expandvars_braced() {
        let mut env = HashMap::new();
        env.insert("APP".into(), "myapp".into());
        assert_eq!(expandvars("${APP}/data", &env, None), "myapp/data");
    }

    #[test]
    fn test_expandvars_missing_no_default() {
        let env = HashMap::new();
        assert_eq!(expandvars("$MISSING", &env, None), "$MISSING");
        assert_eq!(expandvars("${MISSING}", &env, None), "${MISSING}");
    }

    #[test]
    fn test_expandvars_missing_with_default() {
        let env = HashMap::new();
        assert_eq!(expandvars("$MISSING", &env, Some("")), "");
        assert_eq!(expandvars("$MISSING", &env, Some("fallback")), "fallback");
    }

    #[test]
    fn test_expandvars_multiple() {
        let mut env = HashMap::new();
        env.insert("A".into(), "hello".into());
        env.insert("B".into(), "world".into());
        assert_eq!(expandvars("$A $B", &env, None), "hello world");
    }

    #[test]
    fn test_parse_settings_basic() {
        let mut f = NamedTempFile::new().unwrap();
        writeln!(f, "PORT=8080").unwrap();
        writeln!(f, "HOST=localhost").unwrap();
        let mut env = HashMap::new();
        let result = parse_settings(f.path(), &mut env).unwrap();
        assert_eq!(result.get("PORT").unwrap(), "8080");
        assert_eq!(result.get("HOST").unwrap(), "localhost");
    }

    #[test]
    fn test_parse_settings_variable_interpolation() {
        let mut f = NamedTempFile::new().unwrap();
        writeln!(f, "BASE=/opt/app").unwrap();
        writeln!(f, "DATA=$BASE/data").unwrap();
        let mut env = HashMap::new();
        let result = parse_settings(f.path(), &mut env).unwrap();
        assert_eq!(result.get("DATA").unwrap(), "/opt/app/data");
    }

    #[test]
    fn test_parse_settings_comments() {
        let mut f = NamedTempFile::new().unwrap();
        writeln!(f, "# comment").unwrap();
        writeln!(f, "KEY=value").unwrap();
        writeln!(f).unwrap();
        let mut env = HashMap::new();
        let result = parse_settings(f.path(), &mut env).unwrap();
        assert_eq!(result.len(), 1);
        assert_eq!(result.get("KEY").unwrap(), "value");
    }

    #[test]
    fn malformed_line_is_an_error_and_leaves_the_map_untouched() {
        let mut f = NamedTempFile::new().unwrap();
        writeln!(f, "KEY=value").unwrap();
        writeln!(f, "SECRETBADLINE").unwrap();
        let mut env = HashMap::new();
        env.insert("BEFORE".to_string(), "kept".to_string());

        let message = match parse_settings(f.path(), &mut env) {
            Ok(map) => panic!("malformed file parsed as {map:?}"),
            Err(e) => e.to_string(),
        };

        assert!(message.contains(":2:"), "names the line: {message}");
        assert!(
            !message.contains("SECRETBADLINE"),
            "must not echo the line: {message}"
        );
        assert_eq!(
            env.len(),
            1,
            "caller map must not hold part of the file: {env:?}"
        );
    }

    fn parsed(text: &str) -> HashMap<String, String> {
        let mut f = NamedTempFile::new().unwrap();
        f.write_all(text.as_bytes()).unwrap();
        f.flush().unwrap();
        parse_settings(f.path(), &mut HashMap::new()).unwrap()
    }

    #[test]
    fn export_prefix_is_not_part_of_the_key() {
        let env = parsed("export FOO=1\nexport\tBAR=2\nexported=3\n");

        assert_eq!(env.get("FOO").map(String::as_str), Some("1"), "{env:?}");
        assert_eq!(env.get("BAR").map(String::as_str), Some("2"), "{env:?}");
        assert_eq!(env.get("exported").map(String::as_str), Some("3"));
    }

    #[test]
    fn one_pair_of_matching_quotes_is_stripped() {
        let env = parsed("SPACED=\"a b\"\nSINGLE='x'\nMIXED=\"abc'\nLONE=\"\nNESTED='\"q\"'\n");

        assert_eq!(env["SPACED"], "a b");
        assert_eq!(env["SINGLE"], "x");
        assert_eq!(env["MIXED"], "\"abc'");
        assert_eq!(env["LONE"], "\"");
        assert_eq!(env["NESTED"], "\"q\"");
    }

    #[test]
    fn single_quoted_values_are_not_expanded() {
        let env = parsed("BASE=/opt\nRAW='$BASE/x'\nCOOKED=\"$BASE/x\"\n");

        assert_eq!(env["RAW"], "$BASE/x");
        assert_eq!(env["COOKED"], "/opt/x");
    }

    #[test]
    fn indented_comment_is_skipped() {
        let env = parsed("  # a note without an equals sign\n\t# OLD=1\nKEY=value\n");

        assert_eq!(env.len(), 1, "{env:?}");
    }

    #[test]
    fn resolved_settings_are_read_as_written() {
        let mut f = NamedTempFile::new().unwrap();
        f.write_all(b"HOME=/h\nPASS=a$HOME\nQUOTED='x'\n").unwrap();
        f.flush().unwrap();

        let env = parse_resolved_settings(f.path()).unwrap();

        assert_eq!(env["PASS"], "a$HOME");
        assert_eq!(env["QUOTED"], "'x'");
    }

    #[test]
    fn test_parse_settings_missing_file() {
        let mut env = HashMap::new();
        let result = parse_settings(Path::new("/nonexistent/settings"), &mut env).unwrap();
        assert!(result.is_empty());
    }

    #[test]
    fn test_parse_settings_strips_control_chars() {
        let mut f = NamedTempFile::new().unwrap();
        f.write_all(b"KEY=hello\x00world\x01test").unwrap();
        f.flush().unwrap();
        let mut env = HashMap::new();
        let result = parse_settings(f.path(), &mut env).unwrap();
        assert_eq!(result.get("KEY").unwrap(), "helloworldtest");
    }

    #[test]
    fn test_write_config_default_separator() {
        let f = NamedTempFile::new().unwrap();
        let mut bag = HashMap::new();
        bag.insert("KEY1".into(), "val1".into());
        bag.insert("KEY2".into(), "val2".into());
        write_config(f.path(), &bag, "=").unwrap();
        let content = std::fs::read_to_string(f.path()).unwrap();
        assert!(content.contains("KEY1=val1\n"));
        assert!(content.contains("KEY2=val2\n"));
    }

    #[test]
    fn test_write_config_custom_separator() {
        let f = NamedTempFile::new().unwrap();
        let mut bag = HashMap::new();
        bag.insert("KEY".into(), "val".into());
        write_config(f.path(), &bag, ": ").unwrap();
        let content = std::fs::read_to_string(f.path()).unwrap();
        assert!(content.contains("KEY: val\n"));
    }
}
