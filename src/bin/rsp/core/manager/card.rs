use super::*;
/// Keep operation identifiers independent of the displayed label and its state.
pub struct Card {
    pub id: String,
    pub title: String,
    pub icon: &'static str,
    pub badge: String,
    pub detail: String,
    pub tone: Color,
    pub commands: Option<Vec<Action>>,
    /// Actual state, keyed by the action that would change it.
    pub switches: Vec<(&'static str, bool)>,
    pub hidden: Vec<&'static str>,
}
impl Card {
    pub fn new(
        id: &str,
        icon: &'static str,
        title: &str,
        badge: &str,
        detail: &str,
        tone: Color,
    ) -> Self {
        Self {
            id: id.into(),
            icon,
            title: title.into(),
            badge: badge.into(),
            detail: detail.into(),
            tone,
            commands: None,
            hidden: vec![],
            switches: vec![],
        }
    }
    pub(super) fn matches(&self, q: &str) -> bool {
        q.is_empty()
            || [&self.id, &self.title, &self.badge, &self.detail]
                .iter()
                .any(|s| s.to_lowercase().contains(q))
    }
}
impl From<Item> for Card {
    fn from(Item(id, line, tone): Item) -> Self {
        Self::new(&id, "◇", line.trim_start_matches([' ', '›']), "", "", tone)
    }
}
#[derive(Clone, Copy)]
pub(super) enum Hit {
    Nav(usize),
    Action(usize),
    Key(KeyCode),
}
impl<M: Model> Manager<M> {
    pub(super) fn selected_card(&self) -> Option<&Card> {
        let pos = if self.target.is_some() {
            self.previous
        } else {
            self.list.idx
        };
        self.shown.get(pos).and_then(|&i| self.rows.get(i))
    }
    pub(super) fn actions(&self, id: &str) -> Vec<Action> {
        let mut a = self
            .selected_card()
            .filter(|c| c.id == id)
            .and_then(|c| c.commands.clone())
            .unwrap_or_else(|| M::actions(id));
        if let Some(card) = self.selected_card().filter(|c| c.id == id) {
            a.retain(|op| !card.hidden.contains(&op.0))
        }
        if !M::tabs(id).is_empty() {
            a.retain(|op| M::section(op.0) == self.section)
        }
        a
    }
    pub(super) fn install(&mut self, rows: Vec<Card>) {
        let notice = std::mem::take(&mut self.list.notice);
        let old = self.selected_card().map(|c| c.id.clone());
        let index = self.list.idx;
        self.section = 0;
        self.rows = rows;
        self.search();
        self.list.idx = self
            .shown
            .iter()
            .position(|&i| Some(&self.rows[i].id) == old.as_ref())
            .unwrap_or(index.min(self.shown.len().saturating_sub(1)));
        if let Some(id) = &self.target {
            if let Some(i) = self.shown.iter().position(|&i| self.rows[i].id == *id) {
                self.previous = i;
                self.list = ListState::default();
            } else {
                self.reset();
            }
        }
        self.list.notice = notice;
    }
}
