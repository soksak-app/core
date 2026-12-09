// The digest that a session process reports for the value of its variable: the 64-bit FNV-1a hash of its bytes, as 16 lowercase
// hexadecimal digits. The check computes the same digest of the fixture value, so the screen proves the value without holding it.

const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const PRIME: u64 = 0x0000_0100_0000_01b3;

/// The 64-bit FNV-1a hash of the bytes as 16 lowercase hexadecimal digits.
pub fn fnv1a64_hex(bytes: &[u8]) -> String {
    let hash = bytes.iter().fold(OFFSET, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(PRIME)
    });
    format!("{hash:016x}")
}
