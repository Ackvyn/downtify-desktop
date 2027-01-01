/// "Add to queue", the way Spotify does it: pure index arithmetic ported from `PlayQueue.kt`.
pub struct PlayQueue;

impl PlayQueue {
    /// The item a newly queued song goes right after, given the items from the
    /// current one on in play order and which of them are queued.
    pub fn anchor(play_order: &[usize], is_queued: impl Fn(usize) -> bool) -> Option<usize> {
        if play_order.is_empty() {
            return None;
        }
        let mut last = 0;
        while last + 1 < play_order.len() && is_queued(play_order[last + 1]) {
            last += 1;
        }
        Some(play_order[last])
    }

    /// A shake order after a song was appended at `new_index`: the new song goes right after `anchor`.
    pub fn shuffle_order_with(order: &[usize], anchor: usize, new_index: usize) -> Vec<usize> {
        match order.iter().position(|&x| x == anchor) {
            None => {
                let mut out = order.to_vec();
                out.push(new_index);
                out
            }
            Some(at) => {
                let mut out = order[..=at].to_vec();
                out.push(new_index);
                out.extend_from_slice(&order[at + 1..]);
                out
            }
        }
    }

    /// A shuffle order with `item` taken out and put right after `anchor`.
    pub fn move_after(order: &[usize], item: usize, anchor: usize) -> Vec<usize> {
        if item == anchor {
            return order.to_vec();
        }
        let without: Vec<usize> = order.iter().copied().filter(|&x| x != item).collect();
        match without.iter().position(|&x| x == anchor) {
            None => order.to_vec(),
            Some(at) => {
                let mut out = without[..=at].to_vec();
                out.push(item);
                out.extend_from_slice(&without[at + 1..]);
                out
            }
        }
    }

    /// The index to hand a move so the item at `from` ends up right after the item now at `anchor`.
    pub fn move_target(from: usize, anchor: usize) -> usize {
        if from < anchor {
            anchor
        } else {
            anchor + 1
        }
    }

    /// Whether a song dragged between two others belongs to "Next in queue".
    pub fn queued_after_move(previous_queued: Option<bool>, next_queued: Option<bool>, was_queued: bool) -> bool {
        match (previous_queued, next_queued) {
            (Some(false), _) => false,
            (_, Some(true)) => true,
            _ => was_queued,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anchor_skips_gap() {
        let order = [2, 5, 1, 3];
        let queued = [5usize, 1];
        assert_eq!(PlayQueue::anchor(&order, |i| queued.contains(&i)), Some(1));
        assert_eq!(PlayQueue::anchor(&order, |i| i == 5), Some(5));
    }

    #[test]
    fn shuffle_insert_after_anchor() {
        let order = [0, 2, 1];
        assert_eq!(PlayQueue::shuffle_order_with(&order, 2, 3), vec![0, 2, 3, 1]);
    }
}
