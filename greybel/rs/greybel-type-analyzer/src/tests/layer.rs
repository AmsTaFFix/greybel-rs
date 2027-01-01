use super::*;

#[test]
fn should_keep_changes_of_a_list_out_of_its_copies() {
    let mut list: LayeredVec<u8> = [1, 2, 3].into_iter().collect();

    list.share();

    let mut copy = list.clone();

    copy[1] = 20;
    copy.push(4);
    list.push(5);

    assert_eq!(copy.iter().copied().collect::<Vec<_>>(), [1, 20, 3, 4]);
    assert_eq!((copy[1], copy[3], copy.len()), (20, 4, 4));
    assert_eq!(list.iter().copied().collect::<Vec<_>>(), [1, 2, 3, 5]);
}

#[test]
fn should_share_a_changed_list_again() {
    let mut list: LayeredVec<u8> = [1, 2].into_iter().collect();

    list.share();

    let old = list.clone();

    list[0] = 10;
    list.push(3);
    list.share();

    assert_eq!(list.iter().copied().collect::<Vec<_>>(), [10, 2, 3]);
    assert_eq!(list.clone(), [10, 2, 3].into_iter().collect());
    assert_eq!(old, [1, 2].into_iter().collect());
}

#[test]
fn should_keep_changes_of_a_map_out_of_its_copies() {
    let mut map: LayeredMap<&str, Vec<u8>> = LayeredMap::default();

    map.insert("a", vec![1]);
    map.share();

    let mut copy = map.clone();

    copy.get_or_default("a").push(2);
    copy.get_or_default("b").push(3);

    assert_eq!(copy.get("a"), Some(&vec![1, 2]));
    assert_eq!(copy.iter().count(), 2);
    assert_eq!(map.get("a"), Some(&vec![1]));
    assert!(!map.contains_key(&"b"));
}
