//! Bilibili's public AV/BV identifier encoding, following DownKyiCore BiliUtils/BvId.cs.
const DIGITS: &[u8; 58] = b"FcwAPNKTMug3GV5Lj7EJnHpWsx4tb8haYeviqBz6rkCy12mUSDQX9RdoZf";
const LIMIT: u64 = 1 << 51;
const OFFSET: u64 = 23442827791579;

fn permute(bytes: &mut [u8]) {
    bytes.swap(3, 9);
    bytes.swap(4, 7);
}

pub fn convert(input: &str) -> Option<String> {
    let text = input.trim();
    if text.len() == 12 && text.get(..3)?.eq_ignore_ascii_case("BV1") {
        let mut bytes = text.as_bytes().to_owned();
        permute(&mut bytes);
        let mut n = 0;
        for byte in &bytes[3..] {
            n = n * 58 + DIGITS.iter().position(|b| b == byte)? as u64;
        }
        if !(LIMIT..2 * LIMIT).contains(&n) {
            return None;
        }
        let aid = (n - LIMIT) ^ OFFSET;
        return (aid != 0).then(|| format!("av{aid}"));
    }
    let digits = if text.get(..2).is_some_and(|p| p.eq_ignore_ascii_case("av")) {
        &text[2..]
    } else {
        text
    };
    if !digits.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let aid = digits.parse::<u64>().ok()?;
    if !(1..LIMIT).contains(&aid) {
        return None;
    }
    let mut n = (LIMIT | aid) ^ OFFSET;
    let mut bytes = *b"BV1000000000";
    for byte in bytes[3..].iter_mut().rev() {
        *byte = DIGITS[(n % 58) as usize];
        n /= 58;
    }
    permute(&mut bytes);
    String::from_utf8(bytes.to_vec()).ok()
}
