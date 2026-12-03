use super::*;

#[test]
fn equal_stacks_share_one_id() {
    let mut arena = Arena::new(None, &[]);
    let a = arena.child(ROOT, Scope::new(1, 0)).unwrap();
    let b = arena.child(ROOT, Scope::new(1, 0)).unwrap();
    assert_eq!(a, b);
    let deeper = arena.child(a, Scope::new(1, 1)).unwrap();
    assert_ne!(deeper, a);
    assert_eq!(arena.scopes(deeper).count(), 2);
}

#[test]
fn the_outermost_scope_is_the_first_one_pushed() {
    let mut arena = Arena::new(None, &[]);
    let document = arena.child(ROOT, Scope::new(1, 0)).unwrap();
    let deeper = arena.child(document, Scope::new(2, 5)).unwrap();
    assert_eq!(arena.outermost(deeper), Some(Scope::new(1, 0)));
    assert_eq!(arena.outermost(document), Some(Scope::new(1, 0)));
    assert_eq!(arena.outermost(ROOT), None);
}

#[test]
fn equal_states_share_one_id() {
    let mut arena = Arena::new(None, &[]);
    let a = arena.push(ROOT, 3, 7, ROOT).unwrap();
    let b = arena.push(ROOT, 3, 7, ROOT).unwrap();
    assert_eq!(a, b);
    assert_ne!(arena.push(ROOT, 3, 8, ROOT).unwrap(), a);
    assert_eq!(arena.frame(a).depth, 1);
    assert_eq!(arena.frame(a).parent, ROOT);
}

#[test]
fn strings_and_dynamic_scopes_are_interned() {
    let mut arena = Arena::new(None, &[]);
    let a = arena.intern("EOF").unwrap();
    assert_eq!(arena.intern("EOF"), Some(a));
    assert_eq!(arena.string(a), "EOF");
    let scope = arena.named_scope("string.quoted.heredoc.EOF").unwrap();
    let stack = arena.child(ROOT, scope).unwrap();
    assert_eq!(
        arena.scopes(stack).collect::<Vec<_>>(),
        ["string.quoted.heredoc.EOF"]
    );
}

#[test]
fn the_node_limit_stops_new_nodes_only() {
    let mut arena = Arena::new(Some(2), &[]);
    let a = arena.child(ROOT, Scope::new(1, 0)).unwrap();
    assert_eq!(arena.child(ROOT, Scope::new(1, 0)), Some(a));
    assert_eq!(arena.child(ROOT, Scope::new(1, 1)), None);
}

#[test]
fn child_cache_handles_collisions_and_node_limit() {
    let mut arena = Arena::new(Some(200), &[]);
    let mut ids = Vec::new();
    for index in 0..160_u16 {
        let id = arena.child(ROOT, Scope::new(1, index)).unwrap();
        ids.push(id);
    }
    for (index, &expected) in ids.iter().enumerate() {
        let scope = Scope::new(1, u16::try_from(index).unwrap());
        assert_eq!(arena.child(ROOT, scope), Some(expected));
    }
    assert_eq!(arena.scopes.len(), 161);
}
