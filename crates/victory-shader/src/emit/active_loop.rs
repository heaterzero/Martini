//! Conservative control-flow gate for a single EXEC-shrinking latch retry.
//! This is a necessary structural check, not a proof of GPU correctness.

/// A simple loop with a single entry, straight-line body and a single exit.
/// Reject indirect or malformed reachable successors and re-entry from exit.
pub(crate) fn simple_loop(edges: &[Vec<usize>], entry: usize, head: usize, latch: usize, exit: usize) -> bool {
    let n = edges.len();
    if [entry, head, latch, exit].iter().any(|&x| x >= n) || head == exit || latch == exit {
        return false;
    }
    if edges.iter().flatten().any(|&x| x >= n) || edges[latch].as_slice() != [head, exit] {
        return false;
    }
    let mut body = vec![false; n];
    let mut b = head;
    loop {
        if body[b] || b == exit { return false; }
        body[b] = true;
        if b == latch { break; }
        let [next] = edges[b].as_slice() else { return false; };
        b = *next;
    }
    if body[entry] && entry != head { return false; }
    for (from, targets) in edges.iter().enumerate() {
        if !body[from] && targets.iter().any(|&to| body[to] && to != head) { return false; }
    }
    let mut reachable = vec![false; n];
    let mut todo = vec![entry];
    while let Some(b) = todo.pop() {
        if reachable[b] { continue; }
        reachable[b] = true;
        todo.extend(edges[b].iter().copied());
    }
    if !reachable[head] { return false; }
    // Reachable exit cannot re-enter the loop, even through its header.
    let mut seen = vec![false; n];
    let mut stack = vec![exit];
    while let Some(b) = stack.pop() {
        if body[b] { return false; }
        if seen[b] { continue; }
        seen[b] = true;
        stack.extend(edges[b].iter().copied());
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn simple_and_self_loop() {
        assert!(simple_loop(&[vec![1],vec![2],vec![1,3],vec![]],0,1,2,3));
        assert!(simple_loop(&[vec![1],vec![1,2],vec![]],0,1,1,2));
    }
    #[test] fn rejects_side_entry_or_exit() {
        assert!(!simple_loop(&[vec![1,2],vec![2],vec![1,3],vec![]],0,1,2,3));
        assert!(!simple_loop(&[vec![1],vec![2,3],vec![1,3],vec![]],0,1,2,3));
    }
    #[test] fn rejects_reentry_and_bad_indices() {
        assert!(!simple_loop(&[vec![1],vec![2],vec![1,3],vec![1]],0,1,2,3));
        assert!(!simple_loop(&[vec![1],vec![2],vec![1,3],vec![99]],0,1,2,3));
        assert!(!simple_loop(&[vec![],vec![2],vec![1,3],vec![]],0,1,2,3));
    }
    #[test] fn rejects_reversed_latch_and_wrong_entry() {
        assert!(!simple_loop(&[vec![1],vec![2],vec![3,1],vec![]],0,1,2,3));
        assert!(!simple_loop(&[vec![1],vec![2],vec![1,3],vec![]],2,1,2,3));
    }
}
