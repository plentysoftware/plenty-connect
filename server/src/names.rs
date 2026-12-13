//! How two names are told apart (`store.mjs` `nameKey`): case, accents, spacing and look-alike letters don't
//! count, so "alice", "Alice" and "Аlice" (with a Cyrillic А) are the same name.

use unicode_normalization::char::is_combining_mark;
use unicode_normalization::UnicodeNormalization;

fn lookalike(c: char) -> char {
    match c {
        'а' | 'α' => 'a',
        'е' | 'ε' => 'e',
        'о' | 'ο' | '0' => 'o',
        'р' | 'ρ' => 'p',
        'с' => 'c',
        'у' => 'y',
        'х' | 'χ' => 'x',
        'і' | 'ι' => 'i',
        'ј' => 'j',
        'ѕ' => 's',
        'ԁ' => 'd',
        'ɡ' => 'g',
        'һ' => 'h',
        'ӏ' | '1' | '|' => 'l',
        'κ' => 'k',
        'ν' => 'v',
        'τ' => 't',
        'υ' => 'u',
        other => other,
    }
}

/// The name as compared (`nameKey`).
pub fn name_key(name: &str) -> String {
    let base: String = name
        .nfkd()
        .filter(|c| !is_combining_mark(*c))
        .collect::<String>()
        .to_lowercase();
    base.chars()
        .map(lookalike)
        .filter(|c| {
            !(crate::jsstr::js_space(*c) || matches!(c, '.' | '_' | '\'' | '’' | '`' | '-'))
        })
        .map(|c| if c == 'l' { 'i' } else { c })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn look_alike_names_are_the_same() {
        assert_eq!(name_key("Alice"), name_key("Аlice"));
        assert_eq!(name_key(" ALICE "), name_key("alice"));
        assert_eq!(name_key("Bob"), name_key("bоb"));
        assert_ne!(name_key("Bob"), name_key("Rob"));
        assert_eq!(name_key("Zoë O'Neil"), "zoeoneii");
    }
}
