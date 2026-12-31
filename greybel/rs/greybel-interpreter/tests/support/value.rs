use greybel_interpreter::{Heap, Map, Value};

pub fn create_map(heap: &mut Heap, entries: Vec<(Value, Value)>) -> Value {
    Value::Map(heap.add_map_from(entries))
}

pub fn create_list(heap: &mut Heap, items: Vec<Value>) -> Value {
    Value::List(heap.add_list(items))
}

pub struct Equality {
    pub heap: Heap,
    pub list_a: Value,
    pub list_b: Value,
    pub list_c: Value,
    pub table: Map,
    pub map_x: Value,
    pub map_y: Value,
}

impl Default for Equality {
    fn default() -> Self {
        let mut heap = Heap::default();
        let list_a = create_list(&mut heap, vec![0.0.into(), 0.0.into(), 1.0.into()]);
        let list_b = create_list(&mut heap, vec![0.0.into(), 0.0.into(), 1.0.into()]);
        let list_c = create_list(&mut heap, vec![0.0.into(), 1.0.into(), 0.0.into()]);
        let table = heap.add_map_from(vec![(list_a.clone(), "test".into())]);
        let map_x = create_map(
            &mut heap,
            vec![("was".into(), 1.0.into()), ("second".into(), 2.0.into())],
        );
        let map_y = create_map(
            &mut heap,
            vec![("second".into(), 2.0.into()), ("was".into(), 1.0.into())],
        );

        Self {
            heap,
            list_a,
            list_b,
            list_c,
            table,
            map_x,
            map_y,
        }
    }
}

pub fn create_cyclic_maps() -> (Heap, Map, Map) {
    let mut heap = Heap::default();
    let a = heap.add_map();
    let b = heap.add_map();

    a.set(&mut heap, "self".into(), Value::Map(a));
    b.set(&mut heap, "self".into(), Value::Map(b));

    (heap, a, b)
}

pub fn keys(heap: &Heap, map: Map) -> Vec<String> {
    map.entries(heap)
        .keys()
        .map(|key| heap.display(key).to_string())
        .collect()
}

pub fn create_abc_map() -> (Heap, Map) {
    let mut heap = Heap::default();
    let map = heap.add_map_from(["a", "b", "c"].map(|key| (key.into(), 1.0.into())));

    (heap, map)
}
