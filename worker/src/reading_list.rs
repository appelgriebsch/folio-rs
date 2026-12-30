pub struct Tokens {
    pub add: String,
    pub list: String,
}

impl Tokens {
    pub fn new(add: String, list: String) -> Result<Self, &'static str> {
        if add.is_empty() {
            return Err("ADD_TOKEN is missing");
        }
        if list.is_empty() {
            return Err("LIST_TOKEN is missing");
        }
        Ok(Self { add, list })
    }
}

pub fn constant_time_eq(provided: &str, expected: &str) -> bool {
    let provided = provided.as_bytes();
    let expected = expected.as_bytes();
    let mut difference = provided.len() ^ expected.len();
    for (index, expected_byte) in expected.iter().enumerate() {
        let provided_byte = provided.get(index).copied().unwrap_or(0);
        difference |= usize::from(provided_byte ^ expected_byte);
    }
    difference == 0
}

#[cfg(test)]
mod tests {
    use super::{constant_time_eq, Tokens};

    #[test]
    fn constant_time_compare_accepts_equal_tokens() {
        assert!(constant_time_eq("same-token", "same-token"));
    }

    #[test]
    fn constant_time_compare_rejects_unequal_tokens() {
        assert!(!constant_time_eq("first-token", "other-token"));
    }

    #[test]
    fn constant_time_compare_rejects_different_lengths() {
        assert!(!constant_time_eq("short", "much-longer-token"));
        assert!(!constant_time_eq("much-longer-token", "short"));
    }

    #[test]
    fn tokens_require_both_secrets() {
        assert!(Tokens::new("add".to_string(), "list".to_string()).is_ok());
        assert!(Tokens::new(String::new(), "list".to_string()).is_err());
        assert!(Tokens::new("add".to_string(), String::new()).is_err());
    }
}
