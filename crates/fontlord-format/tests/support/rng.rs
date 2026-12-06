//! Детерминированный генератор псевдослучайных байтов для тестов.
//!
//! Собственный генератор (xorshift64) нужен, чтобы не добавлять зависимость
//! ради тестов и чтобы падение теста всегда воспроизводилось.

#![allow(dead_code)]

/// Генератор псевдослучайных чисел xorshift64.
pub struct Rng(u64);

impl Rng {
    /// Создаёт генератор с фиксированным зерном.
    pub fn new(seed: u64) -> Self {
        Self(seed | 1)
    }

    /// Следующее 64-битное число.
    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    /// Случайные байты заданной длины.
    pub fn bytes(&mut self, length: usize) -> Vec<u8> {
        let mut result = Vec::with_capacity(length);
        while result.len() < length {
            result.extend_from_slice(&self.next_u64().to_le_bytes());
        }
        result.truncate(length);
        result
    }
}
