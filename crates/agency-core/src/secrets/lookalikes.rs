//! The characters of other scripts that look like a Latin letter or a hyphen (Unicode's confusables, UTS #39), each
//! read as what it looks like, its case kept, so that a token's start written with one (a Cyrillic `һ` in `ghp_`, a
//! Greek `Α` in `AKIA`, an en dash in `sk-ant-`) is read as that start. The table is closed: a test asks it about every
//! character, so that an entry cannot be added or lost without the test naming it. What NFKC already makes Latin
//! (full-width letters, the letterlike symbols) is not in it, since the text is in NFKC when it is read.

/// What `char` looks like, when it is a letter of another script that looks like a Latin one, or a dash that looks
/// like `-`.
pub(super) fn latin(char: char) -> Option<char> {
    let latin = match char {
        'А' | 'Α' | 'Ꭺ' | 'ꓮ' => 'A',
        'В' | 'Β' | 'Ᏼ' => 'B',
        'С' | 'Ꮯ' => 'C',
        'Е' | 'Ε' | 'Ꭼ' => 'E',
        'Ꮐ' => 'G',
        'Н' | 'Η' | 'Ꮋ' => 'H',
        'І' | 'Ι' => 'I',
        'Ј' | 'Ꭻ' => 'J',
        'К' | 'Κ' | 'Ꮶ' | 'ꓗ' => 'K',
        'Ꮮ' => 'L',
        'М' | 'Μ' | 'Ꮇ' => 'M',
        'Ν' => 'N',
        'О' | 'Ο' => 'O',
        'Р' | 'Ρ' | 'Ꮲ' => 'P',
        'Ԛ' => 'Q',
        'Ѕ' | 'Ꮪ' => 'S',
        'Т' | 'Τ' | 'Ꭲ' => 'T',
        'Ꮩ' => 'V',
        'Ԝ' | 'Ꮃ' => 'W',
        'Х' | 'Χ' => 'X',
        'Ү' | 'Υ' => 'Y',
        'Ζ' | 'Ꮓ' => 'Z',
        'а' | 'α' | 'ɑ' | 'ạ' => 'a',
        'с' => 'c',
        'ԁ' => 'd',
        'е' => 'e',
        'ɡ' | 'ց' | 'ꞡ' => 'g',
        'һ' | 'հ' => 'h',
        'і' | 'ι' | 'ı' | 'ɩ' => 'i',
        'ј' => 'j',
        'ӏ' => 'l',
        'ո' => 'n',
        'о' | 'ο' | 'օ' | 'ⲟ' => 'o',
        'р' | 'ρ' | 'ⲣ' => 'p',
        'ԛ' | 'զ' => 'q',
        'ѕ' | 'ꜱ' => 's',
        'υ' | 'ս' => 'u',
        'ν' => 'v',
        'ԝ' => 'w',
        'х' => 'x',
        'у' | 'γ' => 'y',
        '\u{2010}' | '\u{2012}' | '\u{2013}' | '\u{2014}' | '\u{2043}' | '\u{2212}' => '-',
        _ => return None,
    };
    Some(latin)
}
