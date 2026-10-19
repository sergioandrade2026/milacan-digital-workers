pub fn digits(value: String) -> String {
    value.chars().filter(char::is_ascii_digit).collect()
}
pub fn name(value: String) -> String {
    value
        .chars()
        .filter(|c| c.is_alphabetic() || matches!(c, ' ' | '\'' | '’' | '-'))
        .collect()
}
pub const PASSWORD_PATTERN: &str = r"(?=.*[A-Z])(?=.*[0-9])(?=.*[^A-Za-z0-9\s])\S{8,16}";
pub const PHONE_PATTERN: &str = "[0-9]{10,15}";
pub const CPF_PATTERN: &str = "[0-9]{11}";
pub const CNPJ_PATTERN: &str = "[0-9]{14}";
pub const CEP_PATTERN: &str = "[0-9]{8}";
pub const PASSWORD_HINT: &str =
    "De 8 a 16 caracteres, com letra maiúscula, número e símbolo, sem espaços.";
