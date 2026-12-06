//! История правок: снимки состояния глифа с поддержкой undo/redo/repeat.

/// Максимальное число снимков в истории.
pub const MAX_HISTORY_STEPS: usize = 100;

/// История правок одного глифа.
///
/// Хранит снимки состояния (список элементов) — глифы небольшие,
/// поэтому снимки проще и надёжнее гранулярных команд.
#[derive(Clone, Debug)]
pub struct History<T> {
    /// Снимки состояния, включая текущее.
    states: Vec<T>,
    /// Индекс текущего состояния в `states`.
    cursor: usize,
}

impl<T: Clone> History<T> {
    pub fn new(initial: T) -> Self {
        Self {
            states: vec![initial],
            cursor: 0,
        }
    }

    /// Текущее состояние.
    pub fn current(&self) -> &T {
        &self.states[self.cursor]
    }

    /// Можно ли отменить последнее изменение.
    pub fn can_undo(&self) -> bool {
        self.cursor > 0
    }

    /// Можно ли вернуть отменённое изменение.
    pub fn can_redo(&self) -> bool {
        self.cursor + 1 < self.states.len()
    }

    /// Отменяет последнее изменение.
    pub fn undo(&mut self) -> bool {
        if !self.can_undo() {
            return false;
        }
        self.cursor -= 1;
        true
    }

    /// Возвращает отменённое изменение.
    pub fn redo(&mut self) -> bool {
        if !self.can_redo() {
            return false;
        }
        self.cursor += 1;
        true
    }

    /// Записывает новое состояние, отбрасывая ветку отменённых изменений.
    pub fn push(&mut self, state: T) {
        self.states.truncate(self.cursor + 1);
        self.states.push(state);
        if self.states.len() > MAX_HISTORY_STEPS {
            let overflow = self.states.len() - MAX_HISTORY_STEPS;
            self.states.drain(0..overflow);
        }
        self.cursor = self.states.len() - 1;
    }

    /// Повторяет последнее выполненное действие.
    ///
    /// В текущей реализации повторяется последняя записанная операция:
    /// если состояние уже изменилось, повтор применяет его повторно.
    pub fn repeat(&mut self) -> bool {
        if self.states.len() < 2 {
            return false;
        }
        let last = self.states[self.states.len() - 1].clone();
        self.push(last);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn undo_and_redo_move_cursor() {
        let mut history = History::new(vec![1]);
        assert!(!history.can_undo());
        history.push(vec![1, 2]);
        assert!(history.can_undo());
        assert!(history.undo());
        assert_eq!(history.current(), &vec![1]);
        assert!(history.redo());
        assert_eq!(history.current(), &vec![1, 2]);
    }

    #[test]
    fn push_truncates_redo_branch() {
        let mut history = History::new(0);
        history.push(1);
        history.push(2);
        assert!(history.undo());
        history.push(3);
        assert!(!history.can_redo());
        assert_eq!(*history.current(), 3);
    }

    #[test]
    fn history_is_bounded() {
        let mut history = History::new(0);
        for value in 0..(MAX_HISTORY_STEPS as i32 + 10) {
            history.push(value);
        }
        assert_eq!(history.states.len(), MAX_HISTORY_STEPS);
    }
}
