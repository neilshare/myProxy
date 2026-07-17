pub fn canonical_rule_tag(input: &str) -> Result<String, String> {
    let mut result = String::with_capacity(input.len().min(64));
    let mut pending_separator = false;
    for character in input.trim().chars() {
        if character.is_ascii_alphanumeric() || character == '-' || character == '_' {
            if pending_separator && !result.is_empty() && !result.ends_with('-') {
                result.push('-');
            }
            pending_separator = false;
            if result.len() < 64 {
                result.push(character.to_ascii_lowercase());
            }
        } else {
            pending_separator = true;
        }
    }
    let result = result.trim_matches('-').to_string();
    if result.is_empty() {
        Err("Rule tag must contain an ASCII letter or number".to_string())
    } else {
        let reserved = matches!(
            result.as_str(),
            "con"
                | "prn"
                | "aux"
                | "nul"
                | "com1"
                | "com2"
                | "com3"
                | "com4"
                | "com5"
                | "com6"
                | "com7"
                | "com8"
                | "com9"
                | "lpt1"
                | "lpt2"
                | "lpt3"
                | "lpt4"
                | "lpt5"
                | "lpt6"
                | "lpt7"
                | "lpt8"
                | "lpt9"
        );
        Ok(if reserved {
            format!("rule-{result}")
        } else {
            result
        })
    }
}

#[cfg(test)]
mod tests {
    use super::canonical_rule_tag;

    #[test]
    fn canonicalizes_the_default_human_readable_tag() {
        assert_eq!(canonical_rule_tag("Remote Rule").unwrap(), "remote-rule");
        assert_eq!(canonical_rule_tag("  foo///bar  ").unwrap(), "foo-bar");
        assert_eq!(canonical_rule_tag("CON").unwrap(), "rule-con");
        assert!(canonical_rule_tag("   ").is_err());
    }
}
